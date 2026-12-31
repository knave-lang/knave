use std::path::PathBuf;

use super::entry_span::EntrySpan;
use super::module_alone::ModuleAlone;
use super::probe_mode::ProbeMode;
use super::program_file::ProgramFile;
use super::source_paths::SourcePaths;
use super::terminal::Terminal;
use super::trial_stages::TrialStages;
use crate::core::{BindingId, ModulePath};
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::lint::{ProgramPosition, ProgramRun};
use crate::source::SourceId;
use crate::types::TypedProgram;

pub struct TrialRuns<'t> {
    terminal: &'t mut Terminal,
    files: Vec<&'t ProgramFile>,
    probe_mode: ProbeMode,
}

impl<'t> TrialRuns<'t> {
    pub fn new(
        terminal: &'t mut Terminal,
        files: Vec<&'t ProgramFile>,
        probe_mode: ProbeMode,
    ) -> Self {
        Self {
            terminal,
            files,
            probe_mode,
        }
    }
}

impl ProgramRun for TrialRuns<'_> {
    fn check(&mut self, program: &Program) -> Result<TypedProgram, Diagnostics> {
        TrialStages::check(program)
    }

    fn failing_alone(&self, program: &Program, functions: &[BindingId]) -> Vec<BindingId> {
        match self.probe_mode {
            ProbeMode::Run => TrialStages::failing_alone(program, functions),
            ProbeMode::Skip => Vec::new(),
        }
    }

    fn emit(&self, typed: &TypedProgram) -> Option<String> {
        TrialStages::emit(typed, EntrySpan::start())
    }

    fn module_alone(&mut self, beside: ProgramPosition, module: &ModulePath) -> Option<Program> {
        ModuleAlone::new(self.files[beside.index()])
            .within_silently(self.terminal, module.as_str(), |session| session.finish())
            .ok()
    }

    fn source_path(&self, source: SourceId) -> Option<PathBuf> {
        SourcePaths::new(self.terminal.source_report().sources()).canonical(source)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use anstream::ColorChoice;

    use super::TrialRuns;
    use crate::cli::diagnostic_output::RenderedDiagnostics;
    use crate::cli::probe_mode::ProbeMode;
    use crate::cli::terminal::Terminal;
    use crate::cli::terminal_settings::TerminalSettings;
    use crate::lint::ProgramRun;
    use crate::typed_fixtures::TypedSource;

    struct ProbedRuns;

    impl ProbedRuns {
        const NEEDS_ITS_DECLARATION: &str =
            "(defenum failure (number (parse-error int)) (flag (parse-error bool)))
(type both (fn ((ref str)) (result int failure)))
(defn both (text)
  (let (flag (try (the (result bool (parse-error bool)) (parse text)))
        number (try (the (result int (parse-error int)) (parse text))))
    (ok (if flag number 0))))
(defn main () (println (unwrap-ok (both \"1\"))))";

        fn refused(probe_mode: ProbeMode) -> usize {
            let source = TypedSource::expand(Self::NEEDS_ITS_DECLARATION);
            let rendered = RenderedDiagnostics::new(ColorChoice::Never);
            let mut terminal = Terminal::new(TerminalSettings::reporting_to(Rc::new(rendered)));
            let declared = source.binding_named("both");
            TrialRuns::new(&mut terminal, Vec::new(), probe_mode)
                .failing_alone(source.program(), &[declared])
                .len()
        }
    }

    #[test]
    fn only_a_run_with_the_probe_refuses_a_body_that_fails_alone() {
        assert_eq!(ProbedRuns::refused(ProbeMode::Run), 1);
        assert_eq!(ProbedRuns::refused(ProbeMode::Skip), 0);
    }
}
