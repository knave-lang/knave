use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use crate::emitted_rust::EmittedRust;
use crate::knave_standard_error::KnaveStandardError;
use crate::needless_type_warnings::NeedlessTypeWarnings;
use crate::scratch_directory::ScratchDirectory;
use crate::subject_program::SubjectProgram;
use crate::timed_command::{Completion, Finished, TimedCommand};
use crate::tool_run::ToolRun;
use crate::top_level_definitions::TopLevelDefinitions;
use crate::verdict::Verdict;

pub struct KnaveInvocation<'a> {
    binary: &'a Path,
    program: &'a SubjectProgram,
    directory: &'a ScratchDirectory,
}

impl<'a> KnaveInvocation<'a> {
    const TOOL: &'static str = "knave";
    const PROGRAM_ERRORS: i32 = 1;
    const CHECK: &'static str = "check";
    const EMIT: &'static str = "emit";
    const EXPAND: &'static str = "expand";
    const WAIVE_OWNERSHIP_REFUSALS: &'static str = "--waive-ownership-refusals";
    const TYPES: &'static str = "types";
    const LINT: &'static str = "lint";
    const SKIP_BODY_PROBE: &'static str = "--skip-body-probe";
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

    pub fn check(&self, limit: Duration) -> Result<(), Verdict> {
        self.run(&[Self::CHECK], limit).map(|_| ())
    }

    pub fn emit(&self, limit: Duration) -> Result<EmittedRust, Verdict> {
        self.run(&[Self::EMIT], limit)
            .map(|finished| EmittedRust::of(finished, self.program))
    }

    pub fn emit_waiving_ownership_refusals(&self, limit: Duration) -> Result<EmittedRust, Verdict> {
        self.run(&[Self::EMIT, Self::WAIVE_OWNERSHIP_REFUSALS], limit)
            .map(|finished| EmittedRust::of(finished, self.program))
    }

    pub fn types(&self, limit: Duration) -> Result<String, Verdict> {
        self.run(&[Self::TYPES], limit)
            .map(|finished| String::from_utf8_lossy(&finished.stdout).into_owned())
    }

    pub fn needless_types(&self, limit: Duration) -> Result<NeedlessTypeWarnings, Verdict> {
        self.linted(&[Self::LINT], limit)
    }

    pub fn needless_types_skipping_the_probe(
        &self,
        limit: Duration,
    ) -> Result<NeedlessTypeWarnings, Verdict> {
        self.linted(&[Self::LINT, Self::SKIP_BODY_PROBE], limit)
    }

    fn linted(&self, arguments: &[&str], limit: Duration) -> Result<NeedlessTypeWarnings, Verdict> {
        let finished = ToolRun::of(Self::TOOL).finished(self.completion(arguments, limit))?;
        if self.lint_finished(&finished) {
            let stderr = String::from_utf8_lossy(&finished.stderr);
            Ok(NeedlessTypeWarnings::of(&stderr))
        } else {
            Err(self.refused(&finished, limit))
        }
    }

    fn lint_finished(&self, finished: &Finished) -> bool {
        let stderr = String::from_utf8_lossy(&finished.stderr);
        let only_warned = finished.status.code() == Some(Self::PROGRAM_ERRORS)
            && (KnaveStandardError::of(self.program).rejections(&stderr)).is_empty();
        finished.status.success() || only_warned
    }

    fn run(&self, arguments: &[&str], limit: Duration) -> Result<Finished, Verdict> {
        let finished = ToolRun::of(Self::TOOL).finished(self.completion(arguments, limit))?;
        if finished.status.success() {
            Ok(finished)
        } else {
            Err(self.refused(&finished, limit))
        }
    }

    fn completion(&self, arguments: &[&str], limit: Duration) -> std::io::Result<Completion> {
        let mut command = Command::new(self.binary);
        command
            .args(arguments)
            .arg(self.program.entry.as_os_str())
            .current_dir(self.directory.path())
            .env(Self::NO_COLOR, OsStr::new("1"));
        TimedCommand::new(command).run(limit)
    }

    fn refused(&self, finished: &Finished, limit: Duration) -> Verdict {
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
