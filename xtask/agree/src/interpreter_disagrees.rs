use crate::backend_verdicts::BackendVerdicts;
use crate::citation::Citation;
use crate::compiled_debug::CompiledDebug;
use crate::finding::Finding;
use crate::interpreted::Interpreted;
use crate::oracle::Oracle;
use crate::verdict::{ExitKind, RunOutcome, Verdict};

pub struct InterpreterDisagrees;

impl InterpreterDisagrees {
    pub const NAME: &str = "InterpreterDisagrees";
    const STANDARD_OUTPUT: &'static str = "the two runs write different standard output";
    const STANDARD_ERROR: &'static str = "the two runs write different standard error";
    const END: &'static str = "the two runs end differently";

    fn difference(interpreted: &RunOutcome, compiled: &RunOutcome) -> Option<&'static str> {
        [
            (interpreted.stdout != compiled.stdout, Self::STANDARD_OUTPUT),
            (interpreted.stderr != compiled.stderr, Self::STANDARD_ERROR),
            (
                !Self::end_alike(&interpreted.exit, &compiled.exit),
                Self::END,
            ),
        ]
        .into_iter()
        .find_map(|(differs, difference)| differs.then_some(difference))
    }

    fn end_alike(interpreted: &ExitKind, compiled: &ExitKind) -> bool {
        match (interpreted, compiled) {
            (
                ExitKind::Panic { message, .. },
                ExitKind::Panic {
                    message: compiled, ..
                },
            ) => message == compiled,
            _ => interpreted == compiled,
        }
    }
}

impl Oracle for InterpreterDisagrees {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn judge(&self, verdicts: &BackendVerdicts) -> Option<Finding> {
        let (Verdict::Ran(interpreted), Verdict::Ran(compiled)) = (
            verdicts.of(Interpreted::NAME)?,
            verdicts.of(CompiledDebug::NAME)?,
        ) else {
            return None;
        };
        Self::difference(interpreted, compiled).map(|difference| {
            Finding::of(Self::NAME, verdicts, Citation::new(difference, Vec::new()))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::InterpreterDisagrees;
    use crate::compiled_debug::CompiledDebug;
    use crate::interpreted::Interpreted;
    use crate::oracle::Oracle;
    use crate::oracle_fixture::OracleFixture;
    use crate::verdict::{ExitKind, RunOutcome, Verdict};

    struct RunFixture;

    impl RunFixture {
        fn ran(stdout: &str, stderr: &str, exit: ExitKind) -> Verdict {
            Verdict::Ran(RunOutcome {
                stdout: stdout.into(),
                stderr: stderr.into(),
                exit,
            })
        }

        fn panicked(line: &str, message: &str) -> Verdict {
            let exit = ExitKind::Panic {
                first_line: line.to_string(),
                message: message.to_string(),
            };
            Self::ran("", "", exit)
        }

        fn finding(interpreted: Verdict, compiled: Verdict) -> Option<String> {
            let verdicts = OracleFixture::verdicts([
                (Interpreted::NAME, interpreted),
                (CompiledDebug::NAME, compiled),
            ]);
            (InterpreterDisagrees.judge(&verdicts)).map(|finding| finding.summary())
        }
    }

    #[test]
    fn names_the_first_part_of_the_run_that_differs() {
        let compiled = || RunFixture::ran("1\n", "note\n", ExitKind::Code(0));
        let summary = |interpreted| RunFixture::finding(interpreted, compiled());
        assert_eq!(summary(compiled()), None);
        assert_eq!(
            summary(RunFixture::ran("2\n", "", ExitKind::Code(0))).as_deref(),
            Some("the two runs write different standard output")
        );
        assert_eq!(
            summary(RunFixture::ran("1\n", "", ExitKind::Code(0))).as_deref(),
            Some("the two runs write different standard error")
        );
        assert_eq!(
            summary(RunFixture::ran("1\n", "note\n", ExitKind::Code(3))).as_deref(),
            Some("the two runs end differently")
        );
    }

    #[test]
    fn compares_the_message_of_a_panic_and_not_its_first_line() {
        let compiled = || RunFixture::panicked("at main.knv:1:1", "overflow");
        assert_eq!(
            RunFixture::finding(
                RunFixture::panicked("at main.knv:2:2", "overflow"),
                compiled()
            ),
            None
        );
        assert!(
            RunFixture::finding(
                RunFixture::panicked("at main.knv:1:1", "division"),
                compiled()
            )
            .is_some()
        );
    }

    #[test]
    fn finds_nothing_unless_both_sides_ran() {
        let ran = || RunFixture::ran("1\n", "", ExitKind::Code(0));
        let refused = || Verdict::Unsupported("no native".to_string());
        assert_eq!(RunFixture::finding(refused(), ran()), None);
        assert_eq!(RunFixture::finding(ran(), refused()), None);
    }
}
