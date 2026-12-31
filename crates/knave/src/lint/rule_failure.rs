use crate::diagnostic::{Diagnostic, DiagnosticRenderer, Diagnostics};
use crate::source::SourceMap;

#[derive(Debug)]
pub struct RuleFailure {
    report: String,
}

impl RuleFailure {
    pub fn of(diagnostic: Diagnostic, sources: &SourceMap) -> Self {
        Self {
            report: DiagnosticRenderer::plain(sources).render_all(&Diagnostics::from(diagnostic)),
        }
    }

    pub fn report(&self) -> &str {
        &self.report
    }
}
