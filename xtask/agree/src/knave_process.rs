use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::knave_standard_error::KnaveStandardError;
use crate::scratch_directory::ScratchDirectory;
use crate::subject_program::SubjectProgram;
use crate::timed_command::{Completion, Finished, TimedCommand};
use crate::tool_run::ToolRun;
use crate::top_level_definitions::TopLevelDefinitions;
use crate::verdict::{Rejection, Verdict};

#[derive(Clone, Copy)]
pub struct KnaveProcess<'a> {
    binary: &'a Path,
    program: &'a SubjectProgram,
    directory: &'a ScratchDirectory,
}

impl<'a> KnaveProcess<'a> {
    const TOOL: &'static str = "knave";
    pub const PROGRAM_ERRORS: i32 = 1;
    const EXPAND: &'static str = "expand";
    const NO_COLOR: &'static str = "NO_COLOR";

    pub fn new(
        binary: &'a Path,
        program: &'a SubjectProgram,
        directory: &'a ScratchDirectory,
    ) -> Self {
        Self {
            binary,
            program,
            directory,
        }
    }

    pub fn finished(&self, arguments: &[&str], limit: Duration) -> Result<Finished, Verdict> {
        ToolRun::of(Self::TOOL).finished(self.completion(arguments, limit))
    }

    pub fn rejections(&self, finished: &Finished) -> Vec<Rejection> {
        let stderr = String::from_utf8_lossy(&finished.stderr);
        KnaveStandardError::of(self.program).rejections(&stderr)
    }

    pub fn succeeded(&self, arguments: &[&str], limit: Duration) -> Result<Finished, Verdict> {
        let finished = self.finished(arguments, limit)?;
        if finished.status.success() {
            Ok(finished)
        } else {
            Err(self.refused(&finished, limit))
        }
    }

    pub fn completion(&self, arguments: &[&str], limit: Duration) -> io::Result<Completion> {
        let mut command = Command::new(self.binary);
        command
            .args(arguments)
            .arg(self.program.entry.as_os_str())
            .current_dir(self.directory.path())
            .env(Self::NO_COLOR, OsStr::new("1"));
        TimedCommand::new(command).run(limit)
    }

    pub fn refused(&self, finished: &Finished, limit: Duration) -> Verdict {
        let stderr = String::from_utf8_lossy(&finished.stderr);
        match finished.status.code() {
            Some(Self::PROGRAM_ERRORS) => self.rejected(&stderr, limit),
            _ => Verdict::Unsupported(format!("knave failed: {stderr}")),
        }
    }

    fn rejected(&self, stderr: &str, limit: Duration) -> Verdict {
        let mut rejections = KnaveStandardError::of(self.program).rejections(stderr);
        if rejections.iter().any(TopLevelDefinitions::needs_reach) {
            match self.expanded_definitions(limit) {
                Ok(expanded) => expanded.mark_reached(&mut rejections),
                Err(verdict) => return verdict,
            }
        }
        Verdict::Rejected(rejections)
    }

    fn expanded_definitions(&self, limit: Duration) -> Result<TopLevelDefinitions, Verdict> {
        match self.completion(&[Self::EXPAND], limit) {
            Ok(Completion::Finished(expanded)) if expanded.status.success() => Ok(
                TopLevelDefinitions::of_text(&String::from_utf8_lossy(&expanded.stdout)),
            ),
            _ => Err(Verdict::Unsupported(
                "knave cannot expand the program to learn what `main` reaches".to_string(),
            )),
        }
    }
}
