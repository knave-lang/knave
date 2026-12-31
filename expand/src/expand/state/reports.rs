use crate::expand::names::NameContext;
use crate::expand::problem_report::ProblemReport;
use crate::expand::recovered_errors::RecoveredErrors;

#[derive(Default)]
pub(in crate::expand) struct Reports {
    pub(in crate::expand) problems: ProblemReport,
    pub(in crate::expand) recovered: RecoveredErrors,
    pub(in crate::expand) naming: NameContext,
}
