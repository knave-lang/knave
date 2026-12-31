use std::path::Path;
use std::process::Command;

use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

const DIVISION_BY_ZERO: &str =
    "(defn half (number) (/ 10 number))\n\n(defn main ()\n  (println (half 0)))\n";

pub struct PanickingProgram {
    pub sandbox: Sandbox,
}

impl PanickingProgram {
    pub const REPORT: &str =
        "thread 'main' panicked at halves.knv:1:21:\nattempt to divide by zero\n";
    pub const BACKTRACE_VARIABLE: &str = "RUST_BACKTRACE";
    pub const BACKTRACE_HEADER: &str = "stack backtrace:\n";

    pub fn new(test_name: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(test_name).with_file("halves.knv", DIVISION_BY_ZERO),
        }
    }

    pub fn stderr_with_backtrace(&self, value: &str) -> String {
        self.stderr_of(self.run_command().env(Self::BACKTRACE_VARIABLE, value))
    }

    pub fn stderr_without_backtrace_variable(&self) -> String {
        self.stderr_of(self.run_command().env_remove(Self::BACKTRACE_VARIABLE))
    }

    fn run_command(&self) -> Command {
        self.sandbox
            .command(Path::new(Sandbox::COMPILER), &["run", "halves.knv"])
    }

    fn stderr_of(&self, command: &mut Command) -> String {
        Outcome::of(command).assert_exit_code(101).stderr()
    }
}
