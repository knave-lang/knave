#[cfg(target_os = "linux")]
use std::fs;
use std::path::Path;
use std::process::Stdio;

use super::Sandbox;
use crate::support::outcome::Outcome;

impl Sandbox {
    #[cfg(target_os = "linux")]
    const FULL_DEVICE: &str = "/dev/full";

    pub fn compiler_writing_to_a_closed_pipe(&self, arguments: &[&str]) -> Outcome {
        self.compiler_writing_to(Self::closed_pipe(), arguments)
    }

    pub fn compiler_with_a_closed_standard_error(&self, arguments: &[&str]) -> Outcome {
        self.compiler_reporting_to(Self::closed_pipe(), arguments)
    }

    pub fn assert_exit_code_with_a_closed_error_pipe(&self, arguments: &[&str], expected: i32) {
        self.compiler(arguments).assert_exit_code(expected);
        self.compiler_with_a_closed_standard_error(arguments)
            .assert_exit_code(expected);
    }

    fn closed_pipe() -> Stdio {
        let (reader, writer) = std::io::pipe().expect("the test opens a pipe");
        drop(reader);
        Stdio::from(writer)
    }

    #[cfg(target_os = "linux")]
    pub fn compiler_writing_to_a_full_device(&self, arguments: &[&str]) -> Outcome {
        let full_device = fs::OpenOptions::new()
            .write(true)
            .open(Self::FULL_DEVICE)
            .expect("the full device opens");
        self.compiler_writing_to(Stdio::from(full_device), arguments)
    }

    fn compiler_writing_to(&self, standard_output: Stdio, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.stdout(standard_output);
        Outcome::of(&mut command)
    }

    fn compiler_reporting_to(&self, standard_error: Stdio, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.stderr(standard_error);
        Outcome::of(&mut command)
    }
}
