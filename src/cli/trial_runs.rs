use std::path::PathBuf;

use super::body_probe::BodyProbe;
use super::entry_span::EntrySpan;
use super::module_alone::ModuleAlone;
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
    probe: BodyProbe,
}

impl<'t> TrialRuns<'t> {
    pub fn new(terminal: &'t mut Terminal, files: Vec<&'t ProgramFile>, probe: BodyProbe) -> Self {
        Self {
            terminal,
            files,
            probe,
        }
    }
}

impl ProgramRun for TrialRuns<'_> {
    fn check(&mut self, program: &Program) -> Result<TypedProgram, Diagnostics> {
        TrialStages::check(program)
    }

    fn failing_alone(&self, program: &Program, functions: &[BindingId]) -> Vec<BindingId> {
        match self.probe {
            BodyProbe::Run => TrialStages::failing_alone(program, functions),
            BodyProbe::Skip => Vec::new(),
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
