use std::fs;
use std::process::{Command, Output};

use super::fixture_glob::FixtureGlob;
use super::scratch_folder::ScratchFolder;
use crate::heavy_run::RunEnvironment;

pub struct TestBinaryProbe {
    command: Command,
}

impl TestBinaryProbe {
    const SNAPSHOT_UPDATE: &str = "INSTA_UPDATE";
    const TEMPORARY_DIRECTORY: &str = "TMPDIR";
    const EXACT: &str = "--exact";
    const INCLUDE_IGNORED: &str = "--include-ignored";

    pub fn of_test(test: &str) -> Self {
        let mut command = RunEnvironment::cleared_test_binary();
        command
            .args([test, Self::EXACT])
            .env_remove(FixtureGlob::VARIABLE)
            .env_remove(Self::SNAPSHOT_UPDATE);
        Self { command }
    }

    pub fn on_owner_override(mut self) -> Self {
        self.command.env(RunEnvironment::OWNER_OVERRIDE, "1");
        self
    }

    pub fn narrowed_by(mut self, glob: &str) -> Self {
        self.command.env(FixtureGlob::VARIABLE, glob);
        self
    }

    pub fn temporary_files_left_behind(mut self) -> usize {
        let temporary = ScratchFolder::named("temporary");
        self.command
            .arg(Self::INCLUDE_IGNORED)
            .env(Self::TEMPORARY_DIRECTORY, temporary.path());
        let run = self.output();
        let output = String::from_utf8_lossy(&run.stdout);
        assert!(output.contains("1 passed"), "{output}");
        fs::read_dir(temporary.path())
            .expect("the temporary directory is readable")
            .count()
    }

    pub fn output(mut self) -> Output {
        self.command.output().expect("the test binary starts")
    }
}
