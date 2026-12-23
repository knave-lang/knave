use super::entry_span::EntrySpan;
use super::exit_status::ExitStatus;
use super::interruptible_formatting::InterruptibleFormatting;
use super::source_report::SourceReport;
use super::stage_work::StageWork;
use crate::diagnostic::Diagnostics;
use crate::emit::{EmittedCrate, RustEmitter};
use crate::types::TypedProgram;

pub struct Emission<'a> {
    report: SourceReport<'a>,
    work: &'a mut StageWork,
    formatting: InterruptibleFormatting<'a>,
}

impl<'a> Emission<'a> {
    pub fn new(
        report: SourceReport<'a>,
        work: &'a mut StageWork,
        formatting: InterruptibleFormatting<'a>,
    ) -> Self {
        Self {
            report,
            work,
            formatting,
        }
    }

    pub fn emit(&mut self, program: &TypedProgram) -> Result<EmittedCrate, ExitStatus> {
        let emitted = self.write(RustEmitter::emit(program, EntrySpan::start()))?;
        Ok(emitted.with_panic_report(self.report.sources()))
    }

    pub fn emit_library(&mut self, program: &TypedProgram) -> Result<EmittedCrate, ExitStatus> {
        self.write(RustEmitter::emit_library(program))
    }

    fn write(
        &mut self,
        emission: Result<EmittedCrate, Diagnostics>,
    ) -> Result<EmittedCrate, ExitStatus> {
        let emitted = emission.map_err(|diagnostics| self.report.report(&diagnostics))?;
        self.work.emitted_expressions = Some(emitted.emission.emitted_expressions);
        let written = self.formatting.format_or_keep_unformatted(emitted)?;
        self.work.scanned_tokens = written
            .formatting
            .map(|formatting| formatting.scanned_tokens);
        Ok(written)
    }
}

#[cfg(test)]
mod tests {
    use super::Emission;
    use crate::build::EmittedFormatting;
    use crate::cli::exit_status::ExitStatus;
    use crate::cli::fake_programs::FakePrograms;
    use crate::cli::fake_stages::FakeStages;
    use crate::cli::interruptible_formatting::InterruptibleFormatting;
    use crate::cli::interruption::Interruption;
    use crate::cli::lint_levels::LintLevels;
    use crate::cli::recorded_output::RecordedOutput;
    use crate::cli::source_report::SourceReport;
    use crate::cli::stage_work::StageWork;
    use crate::source::SourceMap;

    struct EmissionFixture {
        sources: SourceMap,
        work: StageWork,
        output: RecordedOutput,
        levels: LintLevels,
        interruption: Interruption,
    }

    impl EmissionFixture {
        fn new(sources: SourceMap) -> Self {
            Self {
                sources,
                work: StageWork::default(),
                output: RecordedOutput::default(),
                levels: LintLevels::default(),
                interruption: Interruption::default(),
            }
        }

        fn emission(&mut self) -> Emission<'_> {
            let formatting = EmittedFormatting::within(EmittedFormatting::TIME_LIMIT);
            Emission::new(
                SourceReport::new(&self.sources, &self.output, &self.levels),
                &mut self.work,
                InterruptibleFormatting::new(formatting, &self.interruption),
            )
        }
    }

    #[test]
    fn emits_formatted_rust_and_records_its_work() {
        let (program, sources) = FakeStages::checked(FakePrograms::PRINTS_A_SUM);
        let mut fixture = EmissionFixture::new(sources);
        let emitted = fixture.emission().emit(&program);
        assert!(emitted.is_ok_and(|emitted| emitted.formatting.is_some()));
        assert!(
            fixture
                .work
                .emitted_expressions
                .is_some_and(|count| count > 0)
        );
        assert!(fixture.work.scanned_tokens.is_some_and(|count| count > 0));
    }

    #[test]
    fn reports_a_program_that_does_not_emit() {
        let (program, sources) = FakeStages::checked(FakePrograms::WITHOUT_MAIN);
        let mut fixture = EmissionFixture::new(sources);
        let status = fixture.emission().emit(&program).err();
        assert_eq!(status, Some(ExitStatus::ProgramErrors));
        assert_eq!(fixture.output.writes(), ["1 diagnostics"]);
    }
}
