mod broken_form;
mod evaluation_inputs;
pub(super) mod evaluation_round;
mod evaluation_rounds;
mod expanded_evaluation;
mod expanded_forms;
pub(super) mod forms_text;
mod lost_impl;
pub(super) mod module_text;
mod round_errors;
mod set_aside_notes;
mod shown_warnings;

use std::ops::Range;
use std::path::{Path, PathBuf};

use super::crate_name::CrateName;
use super::evaluation_output::EvaluationOutput;
use super::evaluation_request::EvaluationRequest;
use super::exit_status::ExitStatus;
use super::library_walk::FetchingStore;
use super::lint_levels::LintLevels;
use super::located_program::LocatedProgram;
use super::located_project::LocatedProject;
use super::module_of_sources::ModuleOfSources;
use super::program_file::ProgramFile;
use super::rustc_route::RustcRoute;
use super::standard_error::StandardError;
use super::temporary_directory::TemporaryDirectory;
use super::terminal::Terminal;
use crate::build::BuildProfile;
use crate::emit::EmittedCrate;
use evaluation_inputs::EvaluationInputs;
use evaluation_rounds::EvaluationRounds;
use expanded_evaluation::CheckedEvaluation;
use forms_text::FormsText;
use module_text::ModuleText;

pub struct EvalCommand {
    module: ModuleText,
    root: Option<PathBuf>,
    forms: FormsText,
    profile: BuildProfile,
    output: Box<dyn EvaluationOutput>,
}

pub struct EvaluationSettings {
    pub profile: BuildProfile,
    pub output: Box<dyn EvaluationOutput>,
}

impl EvalCommand {
    const COMMAND: &str = "eval";

    pub fn new(
        module: ModuleText,
        root: Option<PathBuf>,
        forms: FormsText,
        settings: EvaluationSettings,
    ) -> Self {
        Self {
            module,
            root,
            forms,
            profile: settings.profile,
            output: settings.output,
        }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        self.output.attach(terminal);
        let status = match self.evaluate(terminal) {
            Ok(status) | Err(status) => status,
        };
        self.output.finish(status);
        status
    }

    fn evaluate(&self, terminal: &mut Terminal) -> Result<ExitStatus, ExitStatus> {
        let module = self.load_module(terminal)?;
        let anchor = module.anchor();
        let ranges = self.forms.ranges(terminal, self.module.path(), anchor)?;
        let expanded = self.rounds(module, &ranges).settle(terminal)?;
        terminal
            .source_report()
            .print(&expanded.definition_notes())
            .passed()?;
        let Some(entry) = expanded.entry(terminal)? else {
            return Ok(ExitStatus::Success);
        };
        let shown = expanded.shown_warnings(self.forms.enclosing(anchor));
        let checked = expanded.checked_with_printing(terminal, &entry, &shown)?;
        self.emit_and_run(terminal, checked)
    }

    fn rounds(&self, module: ModuleOfSources, ranges: &[Range<usize>]) -> EvaluationRounds<'_> {
        let request = EvaluationRequest {
            evaluated: self.forms.module_spans(module.anchor(), ranges),
            module,
            set_aside: Vec::new(),
        };
        let inputs = EvaluationInputs {
            module: &self.module,
            forms: &self.forms,
            output: self.output.as_ref(),
        };
        EvaluationRounds::new(inputs, request)
    }

    fn emit_and_run(
        &self,
        terminal: &mut Terminal,
        checked: CheckedEvaluation,
    ) -> Result<ExitStatus, ExitStatus> {
        let emitted = terminal.emission()?.emit(&checked.program)?;
        self.build_and_run(terminal, &emitted, checked.printed_forms)
    }

    fn load_module(&self, terminal: &mut Terminal) -> Result<ModuleOfSources, ExitStatus> {
        let file = self.module_file(terminal)?;
        if self.module.is_reported() {
            terminal.configure(|settings| {
                settings.leveling_lints_by(LintLevels::allowing_every_lint())
            });
        }
        Ok(ModuleOfSources {
            file,
            sources: self.module.load(terminal)?,
        })
    }

    fn module_file(&self, terminal: &mut Terminal) -> Result<ProgramFile, ExitStatus> {
        if let Some(file) = self.module.loaded_file() {
            return Ok(file);
        }
        let path = self.module.path().to_path_buf();
        match &self.root {
            Some(root) => Self::file_within(path, root, terminal),
            None => {
                let program = LocatedProgram::of_file(path, terminal)?;
                Self::refuse_crates(program.project(), terminal)?;
                Ok(program.file().clone())
            }
        }
    }

    fn file_within(
        path: PathBuf,
        root: &Path,
        terminal: &mut Terminal,
    ) -> Result<ProgramFile, ExitStatus> {
        let project = LocatedProject::enter_from(
            &ProgramFile::directory_of(&path),
            terminal,
            FetchingStore::default(),
        )?;
        Self::refuse_crates(project.as_ref(), terminal)?;
        let file = ProgramFile::within(path, root.to_path_buf());
        Ok(LocatedProject::lend_libraries(project.as_ref(), file))
    }

    fn refuse_crates(
        project: Option<&LocatedProject>,
        terminal: &Terminal,
    ) -> Result<(), ExitStatus> {
        match project {
            Some(project) => project.refuse_crates(Self::COMMAND, terminal),
            None => Ok(()),
        }
    }

    fn build_and_run(
        &self,
        terminal: &mut Terminal,
        emitted: &EmittedCrate,
        printed_forms: Vec<usize>,
    ) -> Result<ExitStatus, ExitStatus> {
        let directory = TemporaryDirectory::create().map_err(Self::report_no_build_directory)?;
        let crate_name = CrateName::of(self.module.path());
        let binary = crate_name.path_in(directory.path());
        let route = RustcRoute::new(directory.path().to_path_buf(), &crate_name, &binary);
        terminal
            .crate_build()
            .compile(emitted, &route, self.profile)?;
        Ok(self.output.run(&binary, printed_forms).status())
    }

    fn report_no_build_directory(error: std::io::Error) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: cannot create a build directory: {error}"
        ));
        ExitStatus::Environment
    }
}
