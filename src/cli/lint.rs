use std::fs;
use std::path::Path;

use super::diagnostic_output::StandardErrorMessages;
use super::exit_status::ExitStatus;
use super::library_walk::FetchingStore;
use super::lint_arguments::LintArguments;
use super::linted_programs::LintedPrograms;
use super::loaded_programs::LoadedPrograms;
use super::located_program::LocatedProgram;
use super::located_project::LocatedProject;
use super::path_scope::PathScope;
use super::project_output::ProjectOutput;
use super::project_programs::ProjectPrograms;
use super::standard_error::StandardError;
use super::terminal::Terminal;
use super::unreadable_file::UnreadableFile;

pub struct LintCommand {
    arguments: LintArguments,
}

impl LintCommand {
    pub fn new(arguments: LintArguments) -> Self {
        Self { arguments }
    }

    pub fn run(self, terminal: &mut Terminal) -> ExitStatus {
        ExitStatus::of(self.lint(terminal))
    }

    fn lint(self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        ProjectOutput::reroute(terminal);
        let probe_mode = self.arguments.probe_mode();
        let (loaded, scope) = self.loaded(terminal)?;
        let warned = self.arguments.warned_lints();
        terminal
            .configure(|settings| settings.leveling_lints(|levels| levels.treating_warned(warned)));
        let linted = LintedPrograms::checked(terminal, loaded, &scope);
        let failure = linted.failure();
        let warnings = linted.warnings(terminal, probe_mode)?;
        let report = terminal.source_report();
        let shown = scope.kept(report.sources(), warnings);
        let printed = report.lints().print(&shown).passed();
        failure.map_or(printed, Err)
    }

    fn loaded(&self, terminal: &mut Terminal) -> Result<(LoadedPrograms, PathScope), ExitStatus> {
        match self.arguments.path() {
            None => Self::whole_project(terminal),
            Some(path) => {
                Self::refuse_unreadable(path)?;
                if path.is_dir() {
                    Self::directory(terminal, path)
                } else {
                    Self::file(terminal, path)
                }
            }
        }
    }

    fn refuse_unreadable(path: &Path) -> Result<(), ExitStatus> {
        fs::metadata(path)
            .map(|_| ())
            .map_err(|error| UnreadableFile::new(path, &error).report_to(&StandardErrorMessages))
    }

    fn whole_project(terminal: &mut Terminal) -> Result<(LoadedPrograms, PathScope), ExitStatus> {
        let project = LocatedProgram::of_working_directory(terminal)?
            .into_project()
            .expect("a lint without a path lints a project");
        let programs = ProjectPrograms::new(terminal).with_project(project);
        Ok((programs.into_loaded(), PathScope::everything()))
    }

    fn directory(
        terminal: &mut Terminal,
        path: &Path,
    ) -> Result<(LoadedPrograms, PathScope), ExitStatus> {
        let project = LocatedProject::enter_from(path, terminal, FetchingStore::default())?
            .ok_or_else(|| Self::report_no_project(path))?;
        let programs = ProjectPrograms::new(terminal).with_project(project);
        Ok((programs.into_loaded(), PathScope::under(path)))
    }

    fn file(
        terminal: &mut Terminal,
        path: &Path,
    ) -> Result<(LoadedPrograms, PathScope), ExitStatus> {
        let located = LocatedProgram::of_file(path.to_path_buf(), terminal)?;
        let file = located.file().clone();
        let programs = ProjectPrograms::new(terminal);
        let (programs, scope) = match located.into_project() {
            Some(project) => (
                programs.with_project(project).with_file(file),
                PathScope::under(path),
            ),
            None => (programs.with_lone_file(file), PathScope::everything()),
        };
        Ok((programs.into_loaded(), scope))
    }

    fn report_no_project(directory: &Path) -> ExitStatus {
        StandardError::write_line(format_args!(
            "error: `{}` is in no project\n\
             help: name a file, or a directory inside a project",
            directory.display()
        ));
        ExitStatus::UsageError
    }
}
