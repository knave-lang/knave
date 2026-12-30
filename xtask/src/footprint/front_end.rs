use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use knave_expand::language::Language;

use super::command_line::CommandLine;
use super::finished_process::FinishedProcess;
use super::process_usage::ProcessUsage;
use crate::failure::TaskFailure;

pub struct FrontEnd {
    executable: PathBuf,
}

impl FrontEnd {
    pub fn new(executable: PathBuf) -> Self {
        Self { executable }
    }

    pub fn run_all(
        &self,
        command_lines: &[CommandLine],
        directory: &Path,
    ) -> Result<ProcessUsage, TaskFailure> {
        command_lines
            .iter()
            .try_fold(ProcessUsage::default(), |total, command_line| {
                let usage = self.finish(command_line, directory)?.into_usage()?;
                Ok(total.followed_by(usage))
            })
    }

    pub fn finish(
        &self,
        command_line: CommandLine,
        directory: &Path,
    ) -> Result<FinishedProcess, TaskFailure> {
        let mut command = Command::new(&self.executable);
        command
            .arg0(Language::NAME)
            .args(command_line)
            .current_dir(directory);
        FinishedProcess::run(command)
    }
}
