use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

use crate::failure::WorkflowFailure;

pub struct JobOutputs {
    file: PathBuf,
}

impl JobOutputs {
    pub fn new(file: PathBuf) -> Self {
        Self { file }
    }

    pub fn write(&self, name: &str, value: &str) -> Result<(), WorkflowFailure> {
        OpenOptions::new()
            .append(true)
            .create(true)
            .open(&self.file)
            .and_then(|mut file| writeln!(file, "{name}={value}"))
            .map_err(|error| WorkflowFailure::new(format!("cannot write the output: {error}")))
    }
}
