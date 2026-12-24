use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::program_name::ProgramName;
use crate::build::crate_lock::CrateLock;

pub struct ProgramRecord {
    program: ProgramName,
    directory: PathBuf,
    output_names: BTreeSet<String>,
}

impl ProgramRecord {
    pub fn new(program: ProgramName, directory: PathBuf, output_names: BTreeSet<String>) -> Self {
        Self {
            program,
            directory,
            output_names,
        }
    }

    pub fn program(&self) -> &ProgramName {
        &self.program
    }

    pub fn output_names(&self) -> &BTreeSet<String> {
        &self.output_names
    }

    pub fn replace_output_names(&mut self, names: BTreeSet<String>) {
        self.output_names = names;
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn is_abandoned(&self) -> bool {
        !self.directory.is_dir()
    }

    pub fn is_building(&self) -> bool {
        CrateLock::is_held(&self.directory)
    }
}
