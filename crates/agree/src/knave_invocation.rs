use std::path::Path;
use std::time::Duration;

use crate::emitted_rust::EmittedRust;
use crate::knave_process::KnaveProcess;
use crate::needless_type_warnings::NeedlessTypeWarnings;
use crate::scratch_directory::ScratchDirectory;
use crate::subject_program::SubjectProgram;
use crate::timed_command::Finished;
use crate::verdict::Verdict;

pub struct KnaveInvocation<'a> {
    process: KnaveProcess<'a>,
    program: &'a SubjectProgram,
}

impl<'a> KnaveInvocation<'a> {
    const CHECK: &'static str = "check";
    const EMIT: &'static str = "emit";
    const WAIVE_OWNERSHIP_REFUSALS: &'static str = "--waive-ownership-refusals";
    const TYPES: &'static str = "types";
    const LINT: &'static str = "lint";
    const SKIP_BODY_PROBE: &'static str = "--skip-body-probe";

    pub fn new(
        binary: &'a Path,
        program: &'a SubjectProgram,
        directory: &'a ScratchDirectory,
    ) -> Self {
        Self {
            process: KnaveProcess::new(binary, program, directory),
            program,
        }
    }

    pub fn check(&self, limit: Duration) -> Result<(), Verdict> {
        self.process.succeeded(&[Self::CHECK], limit).map(|_| ())
    }

    pub fn emit(&self, limit: Duration) -> Result<EmittedRust, Verdict> {
        self.process
            .succeeded(&[Self::EMIT], limit)
            .map(|finished| EmittedRust::of(finished, self.program))
    }

    pub fn emit_waiving_ownership_refusals(&self, limit: Duration) -> Result<EmittedRust, Verdict> {
        self.process
            .succeeded(&[Self::EMIT, Self::WAIVE_OWNERSHIP_REFUSALS], limit)
            .map(|finished| EmittedRust::of(finished, self.program))
    }

    pub fn types(&self, limit: Duration) -> Result<String, Verdict> {
        self.process
            .succeeded(&[Self::TYPES], limit)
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
        let finished = self.process.finished(arguments, limit)?;
        if self.lint_finished(&finished) {
            let stderr = String::from_utf8_lossy(&finished.stderr);
            Ok(NeedlessTypeWarnings::of(&stderr))
        } else {
            Err(self.process.refused(&finished, limit))
        }
    }

    fn lint_finished(&self, finished: &Finished) -> bool {
        let only_linted = finished.status.code() == Some(KnaveProcess::PROGRAM_ERRORS)
            && self.process.rejections(finished).is_empty();
        finished.status.success() || only_linted
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::KnaveInvocation;
    use crate::needless_type_warnings::NeedlessTypeWarnings;
    use crate::scratch_directory::ScratchDirectory;
    use crate::subject_program::SubjectProgram;
    use crate::verdict::Verdict;

    struct LintFixture;

    impl LintFixture {
        const LIMIT: Duration = Duration::from_secs(60);

        fn needless_types(tool: &str) -> Result<NeedlessTypeWarnings, Verdict> {
            let entry = PathBuf::from("main.knv");
            let program = SubjectProgram::of_entry("main".into(), entry, String::new());
            let directory = ScratchDirectory::create().expect("a scratch directory");
            KnaveInvocation::new(Path::new(tool), &program, &directory).needless_types(Self::LIMIT)
        }
    }

    #[test]
    fn a_lint_that_exits_with_denied_lints_alone_is_no_refusal() {
        assert!(LintFixture::needless_types("true").is_ok());
        assert!(LintFixture::needless_types("false").is_ok());
    }

    #[test]
    fn a_lint_that_fails_is_a_refusal() {
        assert!(matches!(
            LintFixture::needless_types("ls"),
            Err(Verdict::Unsupported(_))
        ));
    }
}
