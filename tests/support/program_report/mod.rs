mod capture_mode_report;
mod selected_impl_report;

use std::path::Path;

use knave::check::ProgramChecker;
use knave::ownership::{
    EnforcedOwnership, LoanFacts, OwnershipGate, TextDecisions, TextReportOwnership,
    WaivedOwnership,
};
use knave::source::SourceMap;
use knave::types::TypedProgram;

use super::Fixture;
use capture_mode_report::CaptureModeReport;
use selected_impl_report::SelectedImplReport;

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
            SelectedImplReport::new(program, sources).text()
        })
    }

    pub fn capture_modes(path: &Path) -> String {
        Self::of_checked::<EnforcedOwnership>(path, |program, sources| {
            CaptureModeReport::new(program, sources).text()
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
