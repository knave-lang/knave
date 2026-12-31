mod built_programs;
mod closed_outputs;
mod compiler_runs;
mod crate_copies;
mod created_projects;
mod files;
mod git;
mod registry;
mod shared_target;
mod terminal;
mod written_programs;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use knave::language::Language;

use crate::support::exact_name::ExactName;
use crate::support::heavy_run::HeavyTestRun;

pub struct Sandbox {
    pub directory: PathBuf,
}

impl Sandbox {
    pub const COMPILER: &str = env!("CARGO_BIN_EXE_knave");
    pub const CACHE_HOME_VARIABLE: &str = "XDG_CACHE_HOME";
    pub const CACHE_DIRECTORY: &str = "cache";
    pub const CARGO_TARGET_VARIABLE: &str = "CARGO_TARGET_DIR";
    pub const CARGO_BUILD_TARGET_VARIABLE: &str = "CARGO_BUILD_TARGET_DIR";

    pub fn admitted(test_name: &str) -> Self {
        HeavyTestRun::of(&ExactName::from_process()).enforce();
        let directory = std::env::temp_dir().join(format!(
            "{}-cli-{}-{test_name}",
            Language::NAME,
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("the sandbox directory is writable");
        Self { directory }
    }

    pub fn command(&self, program: &Path, arguments: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(arguments).current_dir(&self.directory);
        Self::isolated(&mut command, &self.directory.join(Self::CACHE_DIRECTORY));
        command
    }

    pub fn isolated(command: &mut Command, cache: &Path) {
        command
            .env(Self::CACHE_HOME_VARIABLE, cache)
            .env_remove(Self::CARGO_TARGET_VARIABLE)
            .env_remove(Self::CARGO_BUILD_TARGET_VARIABLE);
    }

    pub fn unsandboxed_cache() -> PathBuf {
        std::env::temp_dir().join(format!(
            "{}-cli-{}-unsandboxed-cache",
            Language::NAME,
            std::process::id()
        ))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.directory).ok();
    }
}
