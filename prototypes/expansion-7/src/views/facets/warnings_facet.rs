use crate::interpret::Warnings;
use crate::state::reports::ProblemReport;
use crate::syntax::Diagnostic;

pub struct WarningsFacet<'h> {
    problems: &'h mut ProblemReport,
}

impl<'h> WarningsFacet<'h> {
    pub fn new(problems: &'h mut ProblemReport) -> Self {
        Self { problems }
    }
}

impl Warnings for WarningsFacet<'_> {
    fn report_warning(&mut self, warning: Diagnostic) {
        self.problems.report(warning);
    }
}
