use std::path::{Path, PathBuf};

use super::build_options::BuildOptions;
use super::entry_argument::EntryArgument;
use super::exit_status::ExitStatus;
use super::finished_program::FinishedProgram;
use super::located_project::{LocatedProject, ProjectStart};
use super::program_binary::ProgramBinary;
use super::standard_error::StandardError;
use super::terminal::Terminal;

pub struct RunCommand {
    entry: EntryArgument,
    options: BuildOptions,
    arguments: Vec<String>,
}

impl RunCommand {
    pub fn new(entry: EntryArgument, options: BuildOptions, arguments: Vec<String>) -> Self {
        Self {
            entry,
            options,
            arguments,
        }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        match self.build(terminal) {
            Ok((binary, arguments)) => FinishedProgram::run_with(&binary, &arguments).status(),
            Err(status) => status,
        }
    }

    fn build(self, terminal: &mut Terminal) -> Result<(PathBuf, Vec<String>), ExitStatus> {
        let runs_the_project = self.entry.defaults_to_project_entry();
        let program = self.entry.locate(terminal)?;
        if let Some(project) = program.project().filter(|_| runs_the_project) {
            Self::refuse_a_project_without_entry(project)?;
        }
        let binary = ProgramBinary::new(&program, &self.options).build(terminal)?;
        Ok((binary, self.arguments))
    }

    fn refuse_a_project_without_entry(project: &LocatedProject) -> Result<(), ExitStatus> {
        let layout = project.entry_layout();
        let name = project.name();
        let problem = match layout.start() {
            ProjectStart::Entry(_) => return Ok(()),
            ProjectStart::Library(_) => {
                format!("project `{name}` is a library and has no entry to run")
            }
            ProjectStart::Tasks | ProjectStart::Nothing => {
                format!("project `{name}` has no entry to run")
            }
        };
        Err(Self::report_no_entry(&problem, layout.paths().entry))
    }

    fn report_no_entry(problem: &str, entry: &Path) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: {problem}\n\
             help: write `{}` with a `main` function, or name a file to run",
            entry.display()
        ));
        ExitStatus::UsageError
    }
}
