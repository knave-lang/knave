use rustc_hash::FxHashSet;

use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::{LoanProblem, LoanProblems};
use super::loan_rules::LoanRules;
use super::outer_uses::OuterUses;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
    outer_uses: OuterUses,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
            outer_uses: OuterUses::default(),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanProblems {
        LoanProblems::one_per_place(
            self.user_functions()
                .flat_map(|lambda| self.body_problems(lambda, ParameterOwner::Function, labeled)),
        )
    }

    fn user_functions(&self) -> impl Iterator<Item = &'p TypedLambda> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }

    fn body_problems(
        &self,
        lambda: &'p TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> Vec<LoanProblem> {
        let facts = BodyWalk::new(&self.rules, &self.outer_uses).walk(lambda);
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect();
        let owned = OwnedValues::new(lambda, owner);
        problems.extend(EscapingLoans::new(&facts, owned).problems(labeled));
        for closure in facts.closures() {
            problems.extend(self.body_problems(closure.lambda(), ParameterOwner::Closure, labeled));
        }
        problems
    }
}
