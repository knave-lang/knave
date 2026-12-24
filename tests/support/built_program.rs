use std::path::{Path, PathBuf};

use super::scratch_folder::ScratchFolder;

pub struct BuiltProgram {
    folder: ScratchFolder,
    binary: PathBuf,
}

impl BuiltProgram {
    pub fn planned_in(folder: ScratchFolder, name: &str) -> Self {
        let binary = folder.path().join(name);
        Self { folder, binary }
    }

    pub fn directory(&self) -> &Path {
        self.folder.path()
    }

    pub fn binary(&self) -> &Path {
        &self.binary
    }
}
