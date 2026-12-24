use std::path::{Path, PathBuf};

use super::program_name::ProgramName;
use super::recorded_output::RecordedOutput;
use crate::build::crate_lock::CrateLock;

pub struct ProgramRecord {
    program: ProgramName,
    directory: PathBuf,
    output: RecordedOutput,
}

impl ProgramRecord {
    pub fn new(program: ProgramName, directory: PathBuf, output: RecordedOutput) -> Self {
        Self {
            program,
            directory,
            output,
        }
    }

    pub fn program(&self) -> &ProgramName {
        &self.program
    }

    pub fn output(&self) -> &RecordedOutput {
        &self.output
    }

    pub fn replace_output(&mut self, output: RecordedOutput) {
        self.output = output;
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
