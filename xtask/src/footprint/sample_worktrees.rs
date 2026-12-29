use std::path::{Path, PathBuf};

use knave_expand::language::Language;

use super::directory::Directory;
use crate::failure::TaskFailure;

pub struct SampleWorktrees<'a> {
    repository: &'a Path,
    worktrees: PathBuf,
}

impl<'a> SampleWorktrees<'a> {
    const PROGRAM: &'static str = "warehouse";
    const CORPUS: &'static str = "tests/fixtures/corpus";
    const PROJECT: &'static str = "xtask/fixtures/footprint/project";
    const SOURCES: &'static str = "src";
    const ENTRY: &'static str = "main";

    pub fn new(repository: &'a Path, worktrees: PathBuf) -> Self {
        Self {
            repository,
            worktrees,
        }
    }

    pub fn create(&self, count: usize) -> Result<Vec<PathBuf>, TaskFailure> {
        (0..count)
            .map(|position| self.create_named(&position.to_string()))
            .collect()
    }

    pub fn create_named(&self, name: &str) -> Result<PathBuf, TaskFailure> {
        let worktree = self.worktrees.join(name);
        Directory::new(&self.repository.join(Self::PROJECT)).copy_to(&worktree)?;
        self.copy_program(&worktree.join(Self::SOURCES))?;
        Ok(worktree)
    }

    fn copy_program(&self, sources: &Path) -> Result<(), TaskFailure> {
        let corpus = self.repository.join(Self::CORPUS);
        let modules = corpus.join(Self::PROGRAM);
        Directory::new(&modules).copy_to(&sources.join(Self::PROGRAM))?;
        let entry = corpus.join(Language::file_name(Self::PROGRAM));
        std::fs::copy(&entry, sources.join(Language::file_name(Self::ENTRY)))
            .map(drop)
            .map_err(|error| TaskFailure::unreadable(&entry, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::temporary_repository::TemporaryRepository;
    use crate::workspace::WorkspaceFixture;

    #[test]
    fn each_worktree_holds_the_program_its_tests_and_its_task() {
        let files = TemporaryRepository::outside_git("sample-worktrees");
        let samples =
            SampleWorktrees::new(WorkspaceFixture::repository_root(), files.root().into());
        let worktrees = samples.create(2).unwrap();
        assert_eq!(worktrees.len(), 2);
        for worktree in worktrees {
            for file in [
                "project.knv",
                "src/main.knv",
                "src/warehouse/book.knv",
                "tests/warehouse.knv",
                "tasks/restock.knv",
            ] {
                assert!(worktree.join(file).is_file(), "{file}");
            }
        }
    }
}
