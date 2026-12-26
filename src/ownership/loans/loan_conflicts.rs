use rustc_hash::FxHashSet;

use super::certain_holdings::CertainHoldings;
use super::checked_body::CheckedBody;
use super::every_borrow_kept::EveryBorrowKept;
use super::every_tie::EveryTie;
use super::function_check::FunctionCheck;
use super::labeled_spans::LabeledSpans;
use super::loan_report::LoanReport;
use super::returned_temporaries::ReturnedTemporaries;
use super::walk_rules::WalkRules;
use crate::ownership::promoted_constants::PromotedConstants;
use crate::ownership::result_ties::ResultTies;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanReport {
        let results = ResultTies::new(self.program);
        let ties = EveryTie::new(&results);
        let holdings = CertainHoldings::new(self.program, &ties, &EveryBorrowKept);
        let check = FunctionCheck {
            program: self.program,
            places: WalkRules::holding(self.program, holdings),
            temporaries: ReturnedTemporaries {
                rules: WalkRules::of(self.program),
                constants: PromotedConstants::new(self.program),
            },
            labeled,
        };
        let mut report = LoanReport::default();
        for lambda in self.user_functions() {
            check.check(&CheckedBody::function(lambda), &mut report);
        }
        let mut reported_spans = FxHashSet::default();
        report
            .conflicts
            .retain(|diagnostic| reported_spans.insert(diagnostic.primary().span()));
        report
    }

    fn user_functions(&self) -> impl Iterator<Item = &'p TypedLambda> + '_ {
        ProgramDefinitions::new(self.program)
            .judged_of_user()
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda.as_ref()),
                _ => None,
            })
    }
}
