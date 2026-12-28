use std::path::{Path, PathBuf};

use super::exit_status::ExitStatus;
use super::module_of_sources::ModuleOfSources;
use super::program_file::ProgramFile;
use super::terminal::Terminal;
use crate::expand::Program;
use crate::modules::ModuleSources;
use crate::source::SourceId;
use crate::types::TypedProgram;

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

    pub fn check(
        &self,
        terminal: &mut Terminal,
        program: &Program,
    ) -> Result<TypedProgram, ExitStatus> {
        match self {
            Self::Loaded(..) => terminal.checking().check_silently(program),
            Self::File(_) | Self::StandardInput(_) => terminal.checking().check(program),
        }
    }
}
