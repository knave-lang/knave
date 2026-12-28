mod capture_mode_line;
mod expression_report;
mod selected_impl_line;

use std::path::Path;

use knave::check::ProgramChecker;
use knave::ownership::{
    EnforcedOwnership, LoanFacts, OwnershipGate, TextDecisions, TextReportOwnership,
    WaivedOwnership,
};
use knave::source::SourceMap;
use knave::types::TypedProgram;

use super::Fixture;
use capture_mode_line::CaptureModeLine;
use expression_report::ExpressionReport;
use selected_impl_line::SelectedImplLine;

pub struct ProgramReport;

impl ProgramReport {
    pub fn loans(path: &Path) -> String {
        Self::of_checked::<WaivedOwnership>(path, |program, sources| {
            LoanFacts::of(program).report(sources)
        })
    }

    pub fn text_decisions(path: &Path) -> String {
        Self::of_checked::<TextReportOwnership>(path, |program, sources| {
            TextDecisions::of(program).report(sources)
        })
    }

    pub fn selected_impls(path: &Path) -> String {
        Self::of_checked::<EnforcedOwnership>(path, |program, sources| {
            let line = SelectedImplLine::new(program, sources);
            ExpressionReport::new(program, sources, line).text()
        })
    }

    pub fn capture_modes(path: &Path) -> String {
        Self::of_checked::<EnforcedOwnership>(path, |program, sources| {
            let line = CaptureModeLine::new(program);
            ExpressionReport::new(program, sources, line).text()
        })
    }

    fn of_checked<Gate: OwnershipGate>(
        path: &Path,
        report: impl FnOnce(&TypedProgram, &SourceMap) -> String,
    ) -> String {
        let mut fixture = Fixture::load(path);
        let checked = fixture
            .expand()
            .and_then(|program| ProgramChecker::check::<Gate>(&program));
        match checked {
            Ok(program) => report(&program, &fixture.sources),
            Err(diagnostics) => fixture.render(&diagnostics),
        }
    }
}
