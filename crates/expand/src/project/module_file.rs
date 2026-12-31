use std::path::{Path, PathBuf};

#[derive(Debug)]
pub enum ModuleFile {
    Written(PathBuf),
    Default(PathBuf),
}

impl ModuleFile {
    pub fn path(&self) -> &Path {
        match self {
            Self::Written(path) | Self::Default(path) => path,
        }
    }

    pub fn is_written(&self) -> bool {
        matches!(self, Self::Written(_))
    }
}
