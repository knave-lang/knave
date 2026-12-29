use std::time::Duration;

use knave_expand::diagnostic::DiagnosticCode;

use crate::knave_process::KnaveProcess;
use crate::panic_report::PanicReport;
use crate::timed_command::{Completion, Finished};
use crate::verdict::{RunOutcome, Verdict};

pub struct InterpretRun<'a> {
    process: KnaveProcess<'a>,
}

impl<'a> InterpretRun<'a> {
    const INTERPRET: &'static str = "interpret";
    const CHECK: &'static str = "check";

    pub fn new(process: KnaveProcess<'a>) -> Self {
        Self { process }
    }

    pub fn verdict(&self, limit: Duration) -> Verdict {
        match self.process.completion(&[Self::INTERPRET], limit) {
            Ok(Completion::Finished(finished)) => self.interpreted(finished, limit),
            Ok(Completion::TimedOut) => Verdict::Ran(RunOutcome::timed_out()),
            Err(error) => Verdict::Unsupported(format!("cannot run knave: {error}")),
        }
    }

    fn interpreted(&self, finished: Finished, limit: Duration) -> Verdict {
        let rejections = self.process.rejections(&finished);
        if rejections.is_empty() {
            return self.without_warnings(finished, limit);
        }
        let uninterpreted = (rejections.iter())
            .find(|rejection| rejection.code == Some(DiagnosticCode::UNINTERPRETED_FORM));
        match uninterpreted {
            Some(refusal) => Verdict::Unsupported(refusal.to_string()),
            None => self.process.refused(&finished, limit),
        }
    }

    fn without_warnings(&self, mut interpreted: Finished, limit: Duration) -> Verdict {
        if interpreted.stderr.is_empty() {
            return Verdict::Ran(PanicReport::outcome(interpreted));
        }
        match self.process.succeeded(&[Self::CHECK], limit) {
            Ok(checked) => {
                if let Some(written) = interpreted.stderr.strip_prefix(&checked.stderr[..]) {
                    interpreted.stderr = written.to_vec();
                }
                Verdict::Ran(PanicReport::outcome(interpreted))
            }
            Err(refused) => refused,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use super::InterpretRun;
    use crate::knave_process::KnaveProcess;
    use crate::scratch_directory::ScratchDirectory;
    use crate::subject_program::SubjectProgram;
    use crate::verdict::{ExitKind, RunOutcome, Verdict};

    struct ScriptedKnave {
        directory: ScratchDirectory,
    }

    impl ScriptedKnave {
        const SHELL: &'static str = "sh";
        const SHORT_LIMIT: Duration = Duration::from_millis(100);
        const LONG_LIMIT: Duration = Duration::from_secs(60);
        const WARNS_THEN_PRINTS: &'static str = "echo 'warning: unused' >&2; echo note >&2; echo 1";

        fn new(interpret: &str, check: &str) -> Self {
            let directory = ScratchDirectory::create().expect("a scratch directory");
            for (command, script) in [("interpret", interpret), ("check", check)] {
                fs::write(directory.path().join(command), script).expect("the script is written");
            }
            Self { directory }
        }

        fn verdict(&self, limit: Duration) -> Verdict {
            let entry = PathBuf::from("main.knv");
            let program = SubjectProgram::of_entry("main".into(), entry, String::new());
            let shell = Path::new(Self::SHELL);
            InterpretRun::new(KnaveProcess::new(shell, &program, &self.directory)).verdict(limit)
        }
    }

    #[test]
    fn a_program_that_passes_the_limit_ran_out_of_time() {
        let knave = ScriptedKnave::new("exec sleep 30", "");
        assert_eq!(
            knave.verdict(ScriptedKnave::SHORT_LIMIT),
            Verdict::Ran(RunOutcome::timed_out())
        );
    }

    #[test]
    fn the_warnings_of_the_compiler_are_no_output_of_the_program() {
        let knave = ScriptedKnave::new(
            ScriptedKnave::WARNS_THEN_PRINTS,
            "echo 'warning: unused' >&2",
        );
        assert_eq!(
            knave.verdict(ScriptedKnave::LONG_LIMIT),
            Verdict::Ran(RunOutcome {
                stdout: b"1\n".to_vec(),
                stderr: b"note\n".to_vec(),
                exit: ExitKind::Code(0),
            })
        );
    }

    #[test]
    fn a_check_that_fails_after_warnings_is_no_run() {
        let knave = ScriptedKnave::new(ScriptedKnave::WARNS_THEN_PRINTS, "exit 3");
        assert!(matches!(
            knave.verdict(ScriptedKnave::LONG_LIMIT),
            Verdict::Unsupported(_)
        ));
    }
}
