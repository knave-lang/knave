use std::path::{Path, PathBuf};

use crate::cli::exit_status::ExitStatus;
use crate::cli::module_of_sources::ModuleOfSources;
use crate::cli::program_file::ProgramFile;
use crate::cli::terminal::Terminal;
use crate::modules::ModuleSources;
use crate::source::SourceId;

pub enum ModuleText {
    File(PathBuf),
    StandardInput(PathBuf),
    Loaded(Box<ModuleOfSources>),
}

impl ModuleText {
    pub fn path(&self) -> &Path {
        match self {
            Self::File(path) | Self::StandardInput(path) => path,
            Self::Loaded(module) => module.file.path(),
        }
    }

    pub fn loaded_file(&self) -> Option<ProgramFile> {
        match self {
            Self::Loaded(module) => Some(module.file.clone()),
            Self::File(_) | Self::StandardInput(_) => None,
        }
    }

    pub fn load(&self, terminal: &mut Terminal) -> Result<Vec<SourceId>, ExitStatus> {
        match self {
            Self::File(path) => Ok(vec![terminal.sources().load(path)?]),
            Self::StandardInput(path) => match ModuleSources::read_standard_input() {
                Ok(text) => Ok(vec![terminal.sources().add(path.display(), text)]),
                Err(error) => Err(ExitStatus::report_unreadable_input(&error)),
            },
            Self::Loaded(module) => Ok(module.sources.clone()),
        }
    }

    pub fn is_reported(&self) -> bool {
        match self {
            Self::Loaded(_) => false,
            Self::File(_) | Self::StandardInput(_) => true,
        }
    }
}
