use super::run_outcome::RunOutcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryPointCheck {
    Enforced,
    Skipped,
}

impl EntryPointCheck {
    pub fn of_run_that_ended(self, outcome: RunOutcome) -> Self {
        match outcome {
            RunOutcome::Accepted => self,
            RunOutcome::Rejected | RunOutcome::Crashed => Self::Skipped,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_accepted_run_keeps_the_check() {
        for check in [EntryPointCheck::Enforced, EntryPointCheck::Skipped] {
            assert_eq!(check.of_run_that_ended(RunOutcome::Accepted), check);
        }
    }

    #[test]
    fn a_run_that_stopped_early_need_not_reach_every_entry_point() {
        for outcome in [RunOutcome::Rejected, RunOutcome::Crashed] {
            assert_eq!(
                EntryPointCheck::Enforced.of_run_that_ended(outcome),
                EntryPointCheck::Skipped
            );
        }
    }
}
