use std::path::{Path, PathBuf};

use rustc_hash::FxHashMap;

use super::located_project::LocatedProject;
use super::program_file::ProgramFile;
use super::source_paths::SourcePaths;
use super::test_runner_program::TestRunnerProgram;
use crate::lint::{FileRole, ProjectFile, ProjectFiles};
use crate::modules::{ProjectFolder, SearchScope};
use crate::source::{SourceId, SourceMap};

pub struct ProjectRoles {
    scope: SearchScope,
    library_root: Option<PathBuf>,
}

impl ProjectRoles {
    pub fn of(project: &LocatedProject) -> Self {
        let layout = project.entry_layout();
        let library_root = project.root().join(layout.paths().library_root);
        Self {
            scope: SearchScope::in_project(project.root()),
            library_root: ProgramFile::canonical(&library_root),
        }
    }

    pub fn files(&self, sources: &SourceMap) -> ProjectFiles {
        let mut files = ProjectFiles::default();
        let paths = SourcePaths::new(sources);
        let mut first_loaded: FxHashMap<PathBuf, SourceId> = FxHashMap::default();
        for source in (0..sources.next_id().index()).map(SourceId::new) {
            let name = sources.file(source).name();
            if name == TestRunnerProgram::RUNNER_SOURCE {
                files.add(source, Self::test_runner(source));
            } else if let Some(canonical) = paths.canonical(source) {
                let role = self.role(Path::new(name), &canonical);
                let first_loaded = *first_loaded.entry(canonical).or_insert(source);
                files.add(source, ProjectFile { first_loaded, role });
            }
        }
        files
    }

    fn test_runner(source: SourceId) -> ProjectFile {
        ProjectFile {
            first_loaded: source,
            role: FileRole::Test,
        }
    }

    fn role(&self, name: &Path, canonical: &Path) -> FileRole {
        if self.library_root.as_deref() == Some(canonical) {
            FileRole::LibraryRoot
        } else if self
            .scope
            .project_folders(name)
            .contains(&ProjectFolder::Tests)
        {
            FileRole::Test
        } else {
            FileRole::Other
        }
    }
}
