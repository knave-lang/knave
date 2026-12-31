use std::process::Output;

use knave_agree::ErrorHeading;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    Accepted,
    Rejected,
    Crashed,
}

impl RunOutcome {
    const REPORTED_PROBLEMS_EXIT_CODE: i32 = 1;
    const NOTE: &'static str = "note: ";

    pub fn of(output: &Output) -> Self {
        match output.status.code() {
            Some(0) => Self::Accepted,
            Some(Self::REPORTED_PROBLEMS_EXIT_CODE) if Self::reports_error(&output.stderr) => {
                Self::Rejected
            }
            Some(Self::REPORTED_PROBLEMS_EXIT_CODE) => Self::Accepted,
            _ => Self::Crashed,
        }
    }

    fn reports_error(stderr: &[u8]) -> bool {
        String::from_utf8_lossy(stderr)
            .lines()
            .any(Self::heads_a_program_error)
    }

    fn heads_a_program_error(line: &str) -> bool {
        match line.strip_prefix(Self::NOTE) {
            Some(noted) => ErrorHeading::read(noted).is_some(),
            None => ErrorHeading::read(line).is_some_and(|heading| heading.refuses_the_program()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::ExitStatus;

    use super::*;

    struct RunOutcomeFixture;

    impl RunOutcomeFixture {
        const EXITED_WITH_SUCCESS: i32 = 0;
        const EXITED_WITH_REPORTED_PROBLEMS: i32 = 256;
        const KILLED_BY_SEGMENTATION_FAULT: i32 = 11;
        const EXITED_WITH_PANIC: i32 = 101 << 8;

        const UNUSED_IMPORT: &'static str = "\
warning[L0808]: `len` is imported but never used
 --> macro_heavy.knv:1:31
  |
1 | (use code concat empty? first len list number-add rest
  |                               ^^^ never used
  |
  = help: remove `len` from this `use`
";
        const DENIED_UNUSED_IMPORT: &'static str = "\
error[L0808]: `len` is imported but never used
 --> macro_heavy.knv:1:31
  |
1 | (use code concat empty? first len list number-add rest
  |                               ^^^ never used
  |
  = help: remove `len` from this `use`
";
        const UNKNOWN_NAME: &'static str = "\
error[L0201]: cannot find `nope` in this scope
 --> bad.knv:1:25
  |
1 | (defn main () (println (nope 1)))
  |                         ^^^^ not found in this scope
";

        const FAILED_LINT_RULE: &'static str = "\
note: error[L0325]: macro code built a list nested too deeply
       --> deep.knv:2:1
        |
      2 | / (def bury (fn (form count)
      3 | |   (if (number-gt count 0) (recur (list form) (number-sub count 1)) form)))
        | |__________________________________________________________________________^ this call builds a list past 4096 levels
        |
        = note: lists that macro code builds nest at most 4096 deep
        = help: make the macro stop nesting, or build a flatter list
        = note: run `knave doc L0325` for an explanation
";

        fn of(raw_wait_status: i32) -> RunOutcome {
            Self::reporting(raw_wait_status, "")
        }

        fn reporting(raw_wait_status: i32, stderr: &str) -> RunOutcome {
            RunOutcome::of(&Output {
                status: ExitStatus::from_raw(raw_wait_status),
                stdout: Vec::new(),
                stderr: stderr.as_bytes().to_vec(),
            })
        }
    }

    #[test]
    fn a_successful_run_is_accepted() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_SUCCESS),
            RunOutcome::Accepted
        ));
    }

    #[test]
    fn a_run_that_reports_program_errors_is_rejected() {
        let warned_and_failed = format!(
            "{}{}",
            RunOutcomeFixture::UNUSED_IMPORT,
            RunOutcomeFixture::UNKNOWN_NAME
        );
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                &warned_and_failed
            ),
            RunOutcome::Rejected
        ));
    }

    #[test]
    fn a_run_that_a_failed_lint_rule_stops_is_rejected() {
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                RunOutcomeFixture::FAILED_LINT_RULE
            ),
            RunOutcome::Rejected
        ));
    }

    #[test]
    fn a_run_that_notes_an_error_without_a_code_is_rejected() {
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                "note: error: the rule stopped\n"
            ),
            RunOutcome::Rejected
        ));
    }

    #[test]
    fn a_run_that_fails_on_warnings_alone_is_accepted() {
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                RunOutcomeFixture::UNUSED_IMPORT
            ),
            RunOutcome::Accepted
        ));
    }

    #[test]
    fn a_run_that_fails_on_denied_lints_alone_is_accepted() {
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                RunOutcomeFixture::DENIED_UNUSED_IMPORT
            ),
            RunOutcome::Accepted
        ));
    }

    #[test]
    fn a_run_that_reports_a_program_error_beside_a_denied_lint_is_rejected() {
        let denied_and_failed = format!(
            "{}{}",
            RunOutcomeFixture::DENIED_UNUSED_IMPORT,
            RunOutcomeFixture::UNKNOWN_NAME
        );
        assert!(matches!(
            RunOutcomeFixture::reporting(
                RunOutcomeFixture::EXITED_WITH_REPORTED_PROBLEMS,
                &denied_and_failed
            ),
            RunOutcome::Rejected
        ));
    }

    #[test]
    fn a_run_killed_by_a_signal_crashed() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::KILLED_BY_SEGMENTATION_FAULT),
            RunOutcome::Crashed
        ));
    }

    #[test]
    fn a_run_that_panicked_crashed() {
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_PANIC),
            RunOutcome::Crashed
        ));
    }
}
