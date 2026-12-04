use std::rc::Rc;

use super::build_options::BuildOptions;
use super::distinct_output::DistinctOutput;
use super::exit_status::ExitStatus;
use super::library_crate::LibraryCrate;
use super::located_program::LocatedProgram;
use super::located_project::{LocatedProject, ProjectStart};
use super::program_binary::ProgramBinary;
use super::program_file::ProgramFile;
use super::separated_batches::SeparatedBatches;
use super::standard_error::StandardError;
use super::terminal::Terminal;
use crate::modules::SearchScope;

pub struct ProjectBuild<'b> {
    program: &'b LocatedProgram,
    project: &'b LocatedProject,
    options: &'b BuildOptions,
}

impl<'b> ProjectBuild<'b> {
    pub fn new(
        program: &'b LocatedProgram,
        project: &'b LocatedProject,
        options: &'b BuildOptions,
    ) -> Self {
        Self {
            program,
            project,
            options,
        }
    }

    pub fn build(&self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        Self::print_each_diagnostic_once(terminal);
        match self.project.entry_layout().start() {
            ProjectStart::Entry(library_root) => {
                self.build_entry_then_library(library_root, terminal)
            }
            ProjectStart::Library(library_root) => {
                LibraryCrate::new(self.project, *library_root, self.options).build(terminal)
            }
            ProjectStart::Tasks => {
                Self::report_nothing_to_build();
                Ok(())
            }
            ProjectStart::Nothing => Err(Self::report_no_program(self.project)),
        }
    }

    fn print_each_diagnostic_once(terminal: &mut Terminal) {
        let separated = Rc::new(SeparatedBatches::new(terminal.diagnostic_output()));
        let distinct = Rc::new(DistinctOutput::new(separated));
        terminal.configure(|settings| settings.rerouted_to(distinct));
    }

    fn build_entry_then_library(
        &self,
        library_root: Option<Box<ProgramFile>>,
        terminal: &mut Terminal,
    ) -> Result<(), ExitStatus> {
        let entry = self.build_entry(terminal);
        let library = match library_root {
            Some(library_root) => {
                let options = self.library_options();
                LibraryCrate::new(self.project, *library_root, &options).build(terminal)
            }
            None => Ok(()),
        };
        entry.and(library)
    }

    fn build_entry(&self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        ProgramBinary::new(self.program, self.options)
            .build(terminal)
            .map(drop)
    }

    fn library_options(&self) -> BuildOptions {
        BuildOptions {
            profile: self.options.profile,
            output: None,
        }
    }

    fn report_nothing_to_build() {
        StandardError::write_line(format_args!(
            "nothing to build: the project has no entry and no library root"
        ));
    }

    fn report_no_program(project: &LocatedProject) -> ExitStatus {
        let layout = project.entry_layout();
        let paths = layout.paths();
        StandardError::write_line(format_args!(
            "error: project `{}` has no entry, no library root and no tasks\n\
             help: write `{}` with a `main` function, write `{}`, \
             or define a task under `{}/`",
            project.name(),
            paths.entry.display(),
            paths.library_root.display(),
            SearchScope::TASKS_DIRECTORY,
        ));
        ExitStatus::UsageError
    }
}
