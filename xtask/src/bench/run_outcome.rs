use std::process::ExitStatus;

pub enum RunOutcome {
    Accepted,
    Rejected,
    Crashed,
}

impl RunOutcome {
    const PROGRAM_ERRORS_EXIT_CODE: i32 = 1;

    pub fn of(status: ExitStatus) -> Self {
        match status.code() {
            Some(0) => Self::Accepted,
            Some(Self::PROGRAM_ERRORS_EXIT_CODE) => Self::Rejected,
            _ => Self::Crashed,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;

    use super::*;

    struct RunOutcomeFixture;

    impl RunOutcomeFixture {
        const EXITED_WITH_SUCCESS: i32 = 0;
        const EXITED_WITH_PROGRAM_ERRORS: i32 = 256;
        const KILLED_BY_SEGMENTATION_FAULT: i32 = 11;
        const EXITED_WITH_PANIC: i32 = 101 << 8;

        fn of(raw_wait_status: i32) -> RunOutcome {
            RunOutcome::of(ExitStatus::from_raw(raw_wait_status))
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
        assert!(matches!(
            RunOutcomeFixture::of(RunOutcomeFixture::EXITED_WITH_PROGRAM_ERRORS),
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
