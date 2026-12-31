use std::fmt;
use std::process::ExitCode;

#[derive(Debug)]
pub struct WorkflowFailure {
    message: String,
}

impl WorkflowFailure {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn report(&self) -> ExitCode {
        println!("::error::{self}");
        ExitCode::FAILURE
    }
}

impl fmt::Display for WorkflowFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}
