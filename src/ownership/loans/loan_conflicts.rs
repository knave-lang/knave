use rustc_hash::FxHashSet;

use super::body_loans::BodyLoans;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::{LoanProblem, LoanProblems};
use crate::ownership::owned_values::OwnedValues;
use crate::ownership::parameter_owner::ParameterOwner;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    loans: BodyLoans<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            loans: BodyLoans::new(program),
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

    fn body_problems<'s>(
        &'s self,
        lambda: &'s TypedLambda,
        owner: ParameterOwner,
        labeled: &LabeledSpans,
    ) -> Vec<LoanProblem> {
        let facts = self.loans.facts(lambda);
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
