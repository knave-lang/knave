use std::fs;
use std::path::{Path, PathBuf};

use crate::failure::TaskFailure;

pub struct ProgramFiles {
    entry: String,
    modules: Vec<ModuleFile>,
}

pub struct ModuleFile {
    pub name: String,
    pub text: String,
}

impl ProgramFiles {
    pub fn single(entry: String) -> Self {
        Self::with_modules(entry, Vec::new())
    }

    pub fn with_modules(entry: String, modules: Vec<ModuleFile>) -> Self {
        Self { entry, modules }
    }

    pub fn write_as(&self, entry_path: &Path) -> Result<(), TaskFailure> {
        let extension = entry_path.extension().unwrap_or_default();
        let directory = entry_path.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(directory).map_err(|error| TaskFailure::unwritable(directory, error))?;
        Self::write(entry_path, &self.entry)?;
        self.modules.iter().try_for_each(|module| {
            let path: PathBuf = directory.join(&module.name).with_extension(extension);
            Self::write(&path, &module.text)
        })
    }

    fn write(path: &Path, text: &str) -> Result<(), TaskFailure> {
        fs::write(path, text).map_err(|error| TaskFailure::unwritable(path, error))
    }
}
