use rustc_hash::FxHashSet;

use super::checked_body::CheckedBody;
use super::escaping_loans::EscapingLoans;
use super::labeled_spans::LabeledSpans;
use super::loan_problems::{LoanProblem, LoanProblems};
use super::loan_rules::LoanRules;
use crate::ownership::every_borrow_kept::EveryBorrowKept;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
    rules: LoanRules<'p>,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self {
            program,
            rules: LoanRules::new(program, ResultTies::new(program), EveryBorrowKept),
        }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanProblems {
        LoanProblems::one_per_place(
            self.user_functions()
                .flat_map(|function| self.body_problems(&function, labeled)),
        )
    }

    fn user_functions(&self) -> impl Iterator<Item = CheckedBody<'p>> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => {
                    Some(CheckedBody::of_function(definition.binding, lambda))
                }
                _ => None,
            })
    }

    fn body_problems(&self, body: &CheckedBody<'p>, labeled: &LabeledSpans) -> Vec<LoanProblem> {
        let facts = body.facts(&self.rules);
        let mut pairs = FxHashSet::default();
        let mut problems: Vec<LoanProblem> = facts
            .conflicts()
            .iter()
            .filter(|conflict| !conflict.is_reported_in(labeled))
            .filter(|conflict| pairs.insert(conflict.spans()))
            .map(|conflict| LoanProblem::conflict(conflict.diagnostic(&self.program.bindings)))
            .collect();
        problems.extend(EscapingLoans::new(&facts, body.owned()).problems(labeled));
        for closure in facts.closures() {
            let closure = CheckedBody::of_closure(closure.lambda());
            problems.extend(self.body_problems(&closure, labeled));
        }
        problems
    }
}
