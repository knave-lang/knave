use super::checked_body::CheckedBody;
use super::function_check::FunctionCheck;
use super::labeled_spans::LabeledSpans;
use super::loan_report::LoanReport;
use super::returned_temporaries::ReturnedTemporaries;
use super::walk_rules::WalkRules;
use crate::ownership::unpromoted_values::UnpromotedValues;
use crate::types::{ProgramDefinitions, TypedExprKind, TypedLambda, TypedProgram};

pub struct LoanConflicts<'p> {
    program: &'p TypedProgram,
}

impl<'p> LoanConflicts<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn check(&self, labeled: &LabeledSpans) -> LoanReport {
        let check = FunctionCheck {
            program: self.program,
            places: WalkRules::of_places(self.program),
            temporaries: ReturnedTemporaries {
                rules: WalkRules::of_temporaries(self.program),
                unpromoted: UnpromotedValues::new(self.program),
            },
            labeled,
        };
        let mut report = LoanReport::default();
        for lambda in self.user_functions() {
            check.check(&CheckedBody::function(lambda), &mut report);
        }
        report.one_problem_per_place()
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
