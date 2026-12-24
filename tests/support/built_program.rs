use std::path::{Path, PathBuf};

use super::scratch_folder::ScratchFolder;

pub struct BuiltProgram {
    _folder: ScratchFolder,
    binary: PathBuf,
}

impl BuiltProgram {
    pub fn new(folder: ScratchFolder, binary: PathBuf) -> Self {
        Self {
            _folder: folder,
            binary,
        }
    }

    pub fn binary(&self) -> &Path {
        &self.binary
    }
}
