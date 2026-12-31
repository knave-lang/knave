use super::entry_argument::EntryArgument;
use super::entry_tree::EntryTree;
use super::exit_status::ExitStatus;
use super::held_files::HeldFiles;
use super::library_tasks::LibraryTasks;
use super::located_program::LocatedProgram;
use super::located_project::LocatedProject;
use super::program_file::ProgramFile;
use super::project_output::ProjectOutput;
use super::task_catalog::TaskCatalog;
use super::task_runners::TaskRunners;
use super::terminal::Terminal;
use crate::ownership::EnforcedOwnership;

pub struct ProjectInspection {
    entry: EntryArgument,
}

impl ProjectInspection {
    pub fn new(entry: EntryArgument) -> Self {
        Self { entry }
    }

    pub fn run(self, terminal: &mut Terminal) -> Result<(), ExitStatus> {
        let program = self.entry.locate(terminal)?;
        let inspected_project = program.default_project();
        let defaults_to_project_entry = inspected_project.is_some();
        let checks_tasks = defaults_to_project_entry || Self::names_a_task_file(&program);
        let skips_entry =
            inspected_project.is_some_and(|project| project.entry_layout().skips_entry());
        ProjectOutput::reroute(terminal);
        let entry = if skips_entry {
            Ok(())
        } else {
            Self::check_program(terminal, program.file())
        };
        let library = match Self::unchecked_library_root(terminal, inspected_project) {
            Some(library_root) => Self::check_program(terminal, &library_root),
            None => Ok(()),
        };
        let Some(project) = program.into_project().filter(|_| checks_tasks) else {
            return entry.and(library);
        };
        let tree = EntryTree::of_tasks(project);
        let tasks = Self::inspect_tasks(terminal, &tree);
        let lent = Self::check_lenders(
            terminal,
            tree.project().filter(|_| defaults_to_project_entry),
        );
        entry.and(library).and(tasks).and(lent)
    }

    fn check_program(terminal: &mut Terminal, file: &ProgramFile) -> Result<(), ExitStatus> {
        terminal.check_file::<EnforcedOwnership>(file).map(drop)
    }

    fn unchecked_library_root(
        terminal: &Terminal,
        project: Option<&LocatedProject>,
    ) -> Option<ProgramFile> {
        let layout = project?.entry_layout();
        let checked = HeldFiles::of(terminal.source_report().sources());
        layout.library_root_outside(&checked)
    }

    fn inspect_tasks(terminal: &mut Terminal, tree: &EntryTree) -> Result<(), ExitStatus> {
        if tree.holds_tasks() {
            Self::check_tasks(terminal, tree)
        } else {
            Ok(())
        }
    }

    fn check_lenders(
        terminal: &mut Terminal,
        project: Option<&LocatedProject>,
    ) -> Result<(), ExitStatus> {
        match project {
            Some(project) => LibraryTasks::check_lenders(terminal, project.task_layout().lending()),
            None => Ok(()),
        }
    }

    fn names_a_task_file(program: &LocatedProgram) -> bool {
        let path = program.file().path();
        program
            .project()
            .is_some_and(|project| project.placement().trees().holds_task(path))
    }

    fn check_tasks(terminal: &mut Terminal, tree: &EntryTree) -> Result<(), ExitStatus> {
        let catalog = TaskCatalog::load(tree, terminal, "")?;
        let warnings = TaskRunners::new(&catalog).check(terminal)?;
        terminal.source_report().print(&warnings).passed()
    }
}
