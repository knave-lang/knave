use rustc_hash::FxHashSet;

use super::body_facts::BodyFacts;
use super::body_walk::BodyWalk;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::{LoanProblem, LoanProblems};
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedDefinition, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

struct CheckedBody<'p> {
    definition: &'p TypedDefinition,
    lambda: &'p TypedLambda,
    owner: ParameterOwner,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanProblems {
        LoanProblems::one_per_place(self.user_functions().flat_map(|(definition, lambda)| {
            let body = CheckedBody {
                definition,
                lambda,
                owner: ParameterOwner::Function,
            };
            let facts = BodyWalk::new(&self.rules).walk_function(definition, lambda);
            self.body_problems(&body, &facts, labeled)
        }))
    }

    fn user_functions(&self) -> impl Iterator<Item = (&'p TypedDefinition, &'p TypedLambda)> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some((definition, lambda.as_ref())),
                _ => None,
            })
    }

    fn body_problems(
        &self,
        body: &CheckedBody<'p>,
        facts: &BodyFacts<'_>,
        labeled: &LabeledSpans,
    ) -> Vec<LoanProblem> {
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect();
        let owned = OwnedValues::new(body.lambda, body.owner);
        problems.extend(EscapingLoans::new(facts, owned).problems(labeled));
        let outlived = OutlivedBorrows::new(self.program, &self.rules, &body.definition.value);
        problems.extend(outlived.problems(facts, labeled));
        for closure in facts.closures() {
            let inner = CheckedBody {
                lambda: closure.lambda(),
                owner: ParameterOwner::Closure,
                ..*body
            };
            let facts = BodyWalk::new(&self.rules).walk(inner.lambda);
            problems.extend(self.body_problems(&inner, &facts, labeled));
        }
        problems
    }
}
