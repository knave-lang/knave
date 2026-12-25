use std::path::{Path, PathBuf};

use super::entry_tree::EntryTree;
use super::exit_status::ExitStatus;
use super::held_files::HeldFiles;
use super::library_tasks::LibraryTasks;
use super::loaded_programs::LoadedPrograms;
use super::located_project::LocatedProject;
use super::nested_projects::NestedProjects;
use super::program_file::ProgramFile;
use super::project_program::ProjectProgram;
use super::project_roles::ProjectRoles;
use super::source_files::SourceFiles;
use super::task_catalog::TaskCatalog;
use super::task_runners::TaskRunners;
use super::terminal::Terminal;
use super::test_entries::TestEntries;
use super::test_runner_program::TestRunnerProgram;
use super::tree_file::TreeFile;
use super::walked_files::WalkedFiles;

pub struct ProjectPrograms<'t> {
    terminal: &'t mut Terminal,
    held: HeldFiles,
    loaded: LoadedPrograms,
    walked: WalkedFiles,
}

impl<'t> ProjectPrograms<'t> {
    const CURRENT_FOLDER: &'static str = ".";

    pub fn new(terminal: &'t mut Terminal) -> Self {
        Self {
            held: HeldFiles::default(),
            terminal,
            loaded: LoadedPrograms::default(),
            walked: WalkedFiles::default(),
        }
    }

    pub fn with_project(mut self, project: LocatedProject) -> Self {
        self.loaded.keep_roles(ProjectRoles::of(&project));
        self.load_entry_and_library_root(&project);
        let project = self.load_tests(project);
        let project = self.load_tasks(project);
        self.load_unreached(&project);
        self.loaded
            .keep_walked_files(std::mem::take(&mut self.walked));
        self
    }

    pub fn with_file(mut self, file: ProgramFile) -> Self {
        self.load_unheld(file);
        self
    }

    pub fn with_lone_file(mut self, file: ProgramFile) -> Self {
        let program = self.entry(file);
        self.loaded.add(program);
        self
    }

    pub fn into_loaded(self) -> LoadedPrograms {
        self.loaded
    }

    fn load_entry_and_library_root(&mut self, project: &LocatedProject) {
        let layout = project.entry_layout();
        if !layout.skips_entry() {
            self.load_entry(layout.entry());
        }
        self.hold_new_sources();
        if let Some(library_root) = layout.library_root_outside(&self.held) {
            self.load_entry(library_root);
        }
    }

    fn load_entry(&mut self, file: ProgramFile) {
        self.held.hold(file.path());
        let program = self.entry(file);
        self.loaded.add(program);
    }

    fn entry(&mut self, file: ProgramFile) -> Result<ProjectProgram, ExitStatus> {
        let source = self.terminal.sources().load(file.path())?;
        let program = self.terminal.expansion().expand(&file, source)?;
        Ok(ProjectProgram { file, program })
    }

    fn load_tests(&mut self, project: LocatedProject) -> LocatedProject {
        if Self::would_build_an_empty_test_program(&project) {
            return project;
        }
        let tree = TestEntries::project_tree(project);
        let program = self.test_program(&tree);
        self.loaded.add(program);
        self.add_walked_tree(&tree);
        Self::project_of(tree)
    }

    fn would_build_an_empty_test_program(project: &LocatedProject) -> bool {
        !project.placement().tests_directory().is_dir()
    }

    fn test_program(&mut self, tree: &EntryTree) -> Result<ProjectProgram, ExitStatus> {
        let module = tree.load(self.terminal)?;
        let file = module.file.clone();
        let program = TestRunnerProgram::new(None).program(self.terminal, module)?;
        Ok(ProjectProgram { file, program })
    }

    fn load_tasks(&mut self, project: LocatedProject) -> LocatedProject {
        let tree = EntryTree::of_tasks(project);
        if tree.holds_tasks() {
            match TaskCatalog::load(&tree, self.terminal, "") {
                Ok(catalog) => self.load_task_program(&catalog),
                Err(status) => self.loaded.add(Err(status)),
            }
            self.add_walked_tree(&tree);
        }
        let project = Self::project_of(tree);
        let lending = project.task_layout().lending();
        let lent = LibraryTasks::check_lenders(self.terminal, lending);
        self.loaded.require(lent);
        project
    }

    fn add_walked_tree(&mut self, tree: &EntryTree) {
        let root = tree.project().map_or(Path::new(""), LocatedProject::root);
        let nested = NestedProjects::under(root);
        let walked = tree.modules().ok().map(|modules| {
            modules
                .files
                .iter()
                .map(TreeFile::path)
                .filter(|path| !nested.hold(path))
                .map(Path::to_path_buf)
                .collect()
        });
        self.walked.add(walked);
    }

    fn load_task_program(&mut self, catalog: &TaskCatalog) {
        self.loaded.require(catalog.exports());
        let program = TaskRunners::new(catalog).program(self.terminal);
        self.loaded.add(program.map(|entered| ProjectProgram {
            file: entered.file,
            program: entered.program,
        }));
    }

    fn project_of(tree: EntryTree) -> LocatedProject {
        tree.into_project()
            .expect("a tree of a project keeps its project")
    }

    fn load_unreached(&mut self, project: &LocatedProject) {
        match SourceFiles::under(project.root().to_path_buf(), project).real_paths_first() {
            Ok(paths) => {
                let files: Vec<PathBuf> = paths
                    .into_iter()
                    .map(Self::without_current_folder)
                    .filter(|path| ProgramFile::canonical(path).is_some())
                    .collect();
                self.walked.add(Some(files.clone()));
                files
                    .into_iter()
                    .for_each(|path| self.load_unheld(project.placement().file_within(path)));
            }
            Err(status) => {
                self.walked.add(None);
                self.loaded.add(Err(status));
            }
        }
    }

    fn without_current_folder(path: PathBuf) -> PathBuf {
        path.strip_prefix(Self::CURRENT_FOLDER)
            .map(Path::to_path_buf)
            .unwrap_or(path)
    }

    fn load_unheld(&mut self, file: ProgramFile) {
        self.hold_new_sources();
        if !self.held.holds(file.path()) {
            self.load_entry(file);
        }
    }

    fn hold_new_sources(&mut self) {
        self.held
            .hold_new_sources(self.terminal.source_report().sources());
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::rc::Rc;

    use super::ProjectPrograms;
    use crate::cli::library_walk::FetchingStore;
    use crate::cli::located_project::LocatedProject;
    use crate::cli::recorded_output::RecordedOutput;
    use crate::cli::temporary_directory::TemporaryDirectory;
    use crate::cli::terminal::Terminal;
    use crate::cli::terminal_settings::TerminalSettings;

    struct ChainFixture {
        directory: TemporaryDirectory,
    }

    impl ChainFixture {
        const FILES: [(&str, &str); 4] = [
            ("project.knv", "(defproject chain)\n"),
            ("src/main.knv", "(defn main () (println 1))\n"),
            (
                "src/lib/a.knv",
                "(use lib/b twice)\n\n(defn four () (twice 2))\n",
            ),
            (
                "src/lib/b.knv",
                "(export twice)\n\n(defn twice (x) (* 2 x))\n",
            ),
        ];
        const LIBRARY_FILES: [(&str, &str); 4] = [
            ("project.knv", "(defproject chain)\n"),
            (
                "src/lib.knv",
                "(use lib/a four)\n\n(export eight)\n\n(defn eight () (* 2 (four)))\n",
            ),
            (
                "src/lib/a.knv",
                "(use lib/b twice)\n\n(export four)\n\n(defn four () (twice 2))\n",
            ),
            (
                "src/lib/b.knv",
                "(export twice)\n\n(defn twice (x) (* 2 x))\n",
            ),
        ];
        const ENTRY_OF_LIBRARY_FILES: [(&str, &str); 3] = [
            ("project.knv", "(defproject chain)\n"),
            (
                "src/main.knv",
                "(use lib eight)\n\n(defn main () (println (eight)))\n",
            ),
            ("src/lib.knv", "(export eight)\n\n(defn eight () 8)\n"),
        ];

        fn new(files: &[(&str, &str)]) -> Self {
            let directory = TemporaryDirectory::create().expect("a scratch directory is created");
            for (path, text) in files {
                let file = directory.path().join(path);
                fs::create_dir_all(file.parent().expect("a file has a folder"))
                    .expect("the scratch directory is writable");
                fs::write(file, text).expect("the scratch directory is writable");
            }
            Self { directory }
        }

        fn loaded_programs(&self) -> usize {
            let mut terminal = Terminal::new(TerminalSettings::reporting_to(Rc::new(
                RecordedOutput::default(),
            )));
            let project =
                LocatedProject::enter_from(self.root(), &mut terminal, FetchingStore::default())
                    .expect("the project reads")
                    .expect("the folder is a project");
            let (programs, failure) = ProjectPrograms::new(&mut terminal)
                .with_project(project)
                .into_loaded()
                .passing(Ok);
            assert!(failure.is_none());
            programs.len()
        }

        fn root(&self) -> &Path {
            self.directory.path()
        }
    }

    #[test]
    fn a_module_that_an_unreached_file_loads_is_not_loaded_again() {
        assert_eq!(ChainFixture::new(&ChainFixture::FILES).loaded_programs(), 2);
    }

    #[test]
    fn a_library_root_loads_before_the_modules_it_reaches() {
        let fixture = ChainFixture::new(&ChainFixture::LIBRARY_FILES);
        assert_eq!(fixture.loaded_programs(), 1);
    }

    #[test]
    fn a_library_root_that_the_entry_loads_is_not_loaded_again() {
        let fixture = ChainFixture::new(&ChainFixture::ENTRY_OF_LIBRARY_FILES);
        assert_eq!(fixture.loaded_programs(), 1);
    }
}
