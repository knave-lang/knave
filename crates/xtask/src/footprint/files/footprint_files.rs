use std::path::{Path, PathBuf};

use super::directory::Directory;
use super::sample_worktrees::SampleWorktrees;
use crate::failure::TaskFailure;

pub struct FootprintFiles<'a> {
    repository: &'a Path,
    scratch: PathBuf,
}

impl<'a> FootprintFiles<'a> {
    const PROGRAMS: &'static str = "crates/xtask/fixtures/footprint/programs";

    pub fn new(repository: &'a Path, scratch: PathBuf) -> Self {
        Self {
            repository,
            scratch,
        }
    }

    pub fn worktrees(&self, purpose: &str) -> SampleWorktrees<'a> {
        SampleWorktrees::new(self.repository, self.scratch.join(purpose))
    }

    pub fn copy_programs(&self) -> Result<PathBuf, TaskFailure> {
        let programs = self.scratch.join("programs");
        Directory::new(&self.repository.join(Self::PROGRAMS)).copy_to(&programs)?;
        Ok(programs)
    }
}
