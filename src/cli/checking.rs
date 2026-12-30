use super::exit_status::ExitStatus;
use super::source_report::SourceReport;
use super::stage_work::StageWork;
use crate::check::ProgramChecker;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::expand::Program;
use crate::ownership::{EnforcedOwnership, OwnershipGate};
use crate::types::TypedProgram;

pub struct Checking<'a> {
    report: SourceReport<'a>,
    work: &'a mut StageWork,
}

impl<'a> Checking<'a> {
    pub fn new(report: SourceReport<'a>, work: &'a mut StageWork) -> Self {
        Self { report, work }
    }

    pub fn check(&mut self, program: &Program) -> Result<TypedProgram, ExitStatus> {
        self.check_showing::<EnforcedOwnership>(program, |_| true)
    }

    pub fn check_silently(&mut self, program: &Program) -> Result<TypedProgram, ExitStatus> {
        self.check_showing::<EnforcedOwnership>(program, |_| false)
    }

    pub fn check_keeping_warnings(
        &mut self,
        program: &Program,
    ) -> Result<TypedProgram, ExitStatus> {
        self.checked::<EnforcedOwnership>(program)
    }

    pub fn check_showing<Gate: OwnershipGate>(
        &mut self,
        program: &Program,
        shown_warning: impl FnMut(&Diagnostic) -> bool,
    ) -> Result<TypedProgram, ExitStatus> {
        let mut typed = self.checked::<Gate>(program)?;
        typed.warnings.retain(shown_warning);
        self.report.print(&typed.warnings).passed()?;
        Ok(typed)
    }

    fn checked<Gate: OwnershipGate>(
        &mut self,
        program: &Program,
    ) -> Result<TypedProgram, ExitStatus> {
        self.check_unreported::<Gate>(program)
            .map_err(|refusal| self.report.report(&refusal))
    }

    pub fn check_unreported<Gate: OwnershipGate>(
        &mut self,
        program: &Program,
    ) -> Result<TypedProgram, Diagnostics> {
        let typed = ProgramChecker::check::<Gate>(program)?;
        self.work.inferred_expressions = Some(typed.checking.inferred_expressions);
        Ok(typed)
    }
}

#[cfg(test)]
mod tests {
    use super::Checking;
    use crate::cli::exit_status::ExitStatus;
    use crate::cli::fake_programs::FakePrograms;
    use crate::cli::fake_stages::FakeStages;
    use crate::cli::lint_levels::LintLevels;
    use crate::cli::recorded_output::RecordedOutput;
    use crate::cli::source_report::SourceReport;
    use crate::cli::stage_work::StageWork;
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::ownership::{EnforcedOwnership, WaivedOwnership};
    use crate::source::SourceMap;

    struct CheckingFixture {
        sources: SourceMap,
        work: StageWork,
        output: RecordedOutput,
        levels: LintLevels,
    }

    impl CheckingFixture {
        const SECOND_TRAIT_PATH: &str = "(deftrait shows (rust \"std::fmt::Display\") i64)\n";

        const TWO_WARNINGS: &str =
            "(deftrait shows (rust \"std::fmt::Display\") i64)\n\n(defstruct u8 :n bool)\n";

        const MOVED_THEN_READ: &str =
            "(defn main ()\n  (local v (vec 1))\n  (local w v)\n  (println (len v) (len w)))\n";

        const UNTIED_IMPLEMENTOR_BORROW: &str = "(defstruct car :model str)\n\n(deftrait named (model-of (fn (self) (ref str))))\n\n(impl named car (model-of (c) (:model c)))\n\n(defn main () (println (model-of (->car \"Leaf\"))))\n";

        fn new() -> Self {
            Self {
                sources: SourceMap::default(),
                work: StageWork::default(),
                output: RecordedOutput::default(),
                levels: LintLevels::default(),
            }
        }

        fn assert_only_ownership_refuses(&mut self, source: &str) {
            let program = FakeStages::expanded(source);
            assert!(self.checking().check(&program).is_err());
            assert!(
                self.checking()
                    .check_showing::<WaivedOwnership>(&program, |_| true)
                    .is_ok()
            );
        }

        fn is_second_trait_path(warning: &Diagnostic) -> bool {
            warning.code() == Some(&DiagnosticCode::SECOND_TRAIT_PATH)
        }

        fn checking(&mut self) -> Checking<'_> {
            Checking::new(
                SourceReport::new(&self.sources, &self.output, &self.levels),
                &mut self.work,
            )
        }
    }

    #[test]
    fn checks_a_program_and_records_its_inferred_expressions() {
        let mut fixture = CheckingFixture::new();
        let program = FakeStages::expanded(FakePrograms::WITHOUT_MAIN);
        assert!(fixture.checking().check(&program).is_ok());
        assert!(
            fixture
                .work
                .inferred_expressions
                .is_some_and(|count| count > 0)
        );
    }

    #[test]
    fn reports_a_program_that_does_not_check() {
        let mut fixture = CheckingFixture::new();
        let program = FakeStages::expanded(FakePrograms::MISTYPED);
        let status = fixture.checking().check(&program).err();
        assert_eq!(status, Some(ExitStatus::ProgramErrors));
        assert_eq!(fixture.output.writes(), ["1 diagnostics"]);
    }

    #[test]
    fn prints_every_warning_of_a_checked_program() {
        let mut fixture = CheckingFixture::new();
        let program = FakeStages::expanded(CheckingFixture::SECOND_TRAIT_PATH);
        let typed = fixture
            .checking()
            .check(&program)
            .expect("the program checks");
        assert_eq!(typed.warnings.len(), 1);
        assert_eq!(fixture.output.writes(), ["1 diagnostics"]);
    }

    #[test]
    fn shows_only_the_warnings_it_is_asked_to_show() {
        let mut fixture = CheckingFixture::new();
        let program = FakeStages::expanded(CheckingFixture::TWO_WARNINGS);
        let typed = fixture
            .checking()
            .check_showing::<EnforcedOwnership>(&program, CheckingFixture::is_second_trait_path)
            .expect("the program checks");
        let codes: Vec<&DiagnosticCode> = typed
            .warnings
            .in_source_order()
            .into_iter()
            .filter_map(|warning| warning.code())
            .collect();
        assert_eq!(codes, [&DiagnosticCode::SECOND_TRAIT_PATH]);
        assert_eq!(fixture.output.writes(), ["1 diagnostics"]);
    }

    #[test]
    fn checks_silently_without_printing_a_warning() {
        let mut fixture = CheckingFixture::new();
        let program = FakeStages::expanded(CheckingFixture::SECOND_TRAIT_PATH);
        let typed = fixture
            .checking()
            .check_silently(&program)
            .expect("the program checks");
        assert!(typed.warnings.is_empty());
        assert!(fixture.output.writes().is_empty());
    }

    #[test]
    fn a_waived_gate_checks_a_program_that_ownership_refuses() {
        CheckingFixture::new().assert_only_ownership_refuses(CheckingFixture::MOVED_THEN_READ);
    }

    #[test]
    fn a_waived_gate_checks_a_program_whose_impl_returns_an_untied_borrow() {
        CheckingFixture::new()
            .assert_only_ownership_refuses(CheckingFixture::UNTIED_IMPLEMENTOR_BORROW);
    }
}
