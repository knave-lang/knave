use super::accepted_programs::AcceptedPrograms;
use super::growth_change::GrowthChange;
use super::missing_subject::MissingSubject;
use crate::failure::TaskFailure;

pub struct GrowthPolicy {
    every_subject: &'static str,
    risen_subjects: &'static str,
    tolerance_percent: u64,
    trailer: &'static str,
    missing_rule: MissingRule,
}

enum MissingRule {
    Fails,
    AcceptedByTrailer,
}

impl GrowthPolicy {
    pub const COUNTERS: Self = Self {
        every_subject: "gated counter",
        risen_subjects: "these counters",
        tolerance_percent: 1,
        trailer: "Counters-Accepted:",
        missing_rule: MissingRule::Fails,
    };

    pub const INSTRUCTIONS: Self = Self {
        every_subject: "stage of any program",
        risen_subjects: "these stages' instruction counts",
        tolerance_percent: 1,
        trailer: "Instructions-Accepted:",
        missing_rule: MissingRule::AcceptedByTrailer,
    };

    pub fn tolerance_percent(&self) -> u64 {
        self.tolerance_percent
    }

    pub fn trailer(&self) -> &'static str {
        self.trailer
    }

    pub fn command_about(&self) -> String {
        format!(
            "Fail when a {} rose more than {}%, unless `--accepted` names its program, as `{}` trailers do",
            self.every_subject, self.tolerance_percent, self.trailer
        )
    }

    pub fn unaccepted_missing(
        &self,
        missing: &MissingSubject,
        accepted: &AcceptedPrograms,
    ) -> Option<TaskFailure> {
        match self.missing_rule {
            MissingRule::Fails => Some(TaskFailure::new(missing.to_string())),
            MissingRule::AcceptedByTrailer => (!accepted.accepts(missing.program())).then(|| {
                TaskFailure::new(format!(
                    "{missing}, and no `{}` trailer names the program",
                    self.trailer
                ))
            }),
        }
    }

    pub fn acceptance_note(
        &self,
        described: &str,
        program: &str,
        accepted: &AcceptedPrograms,
    ) -> String {
        match accepted.accepts(program) {
            true => format!("{described}, and `{}` names the program", self.trailer),
            false => format!(
                "{described}, and no `{}` trailer names the program",
                self.trailer
            ),
        }
    }

    pub fn rises_among<'a>(&self, changes: Vec<GrowthChange<'a>>) -> Vec<GrowthChange<'a>> {
        changes
            .into_iter()
            .filter(|change| change.exceeds(self.tolerance_percent))
            .collect()
    }

    pub fn verdict(
        &self,
        rises: Vec<GrowthChange>,
        accepted: &AcceptedPrograms,
    ) -> Result<String, TaskFailure> {
        let unaccepted: Vec<String> = rises
            .iter()
            .filter(|rise| !accepted.accepts(rise.program()))
            .map(GrowthChange::describe)
            .collect();
        match unaccepted.is_empty() {
            true => Ok(self.pass_line()),
            false => Err(self.failure(&unaccepted)),
        }
    }

    fn pass_line(&self) -> String {
        format!(
            "No {} rose more than {}% outside the programs that `{}` trailers name.\n",
            self.every_subject, self.tolerance_percent, self.trailer
        )
    }

    fn failure(&self, unaccepted: &[String]) -> TaskFailure {
        let list: String = unaccepted
            .iter()
            .map(|rise| format!("\n- {rise}"))
            .collect();
        TaskFailure::new(format!(
            "{} rose more than {}%, and no `{}` trailer names their program:{list}",
            self.risen_subjects, self.tolerance_percent, self.trailer
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::change::Change;

    struct PolicyFixture;

    impl PolicyFixture {
        fn verdict(after: u64, accepted: &[&str]) -> Result<String, String> {
            let changes = vec![
                GrowthChange::new("warehouse", "check", Change::new(1_000, after)),
                GrowthChange::new("orders", "check", Change::new(1_000, 1_000)),
            ];
            let accepted =
                AcceptedPrograms::new(accepted.iter().map(|program| program.to_string()));
            let policy = &GrowthPolicy::INSTRUCTIONS;
            policy
                .verdict(policy.rises_among(changes), &accepted)
                .map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn a_rise_of_exactly_the_tolerance_passes_with_the_pass_line() {
        assert_eq!(
            PolicyFixture::verdict(1_010, &[]).unwrap(),
            "No stage of any program rose more than 1% outside the programs that \
             `Instructions-Accepted:` trailers name.\n"
        );
    }

    #[test]
    fn a_rise_just_over_the_tolerance_fails_with_one_line_per_rise() {
        assert_eq!(
            PolicyFixture::verdict(1_011, &[]).unwrap_err(),
            "these stages' instruction counts rose more than 1%, and no `Instructions-Accepted:` \
             trailer names their program:\n- `warehouse` `check`: 1,000 to 1,011 (+1.10%)"
        );
    }

    #[test]
    fn a_rise_of_an_accepted_program_passes() {
        assert!(PolicyFixture::verdict(2_000, &["warehouse"]).is_ok());
    }

    #[test]
    fn accepting_another_program_does_not_pass_a_rise() {
        assert!(PolicyFixture::verdict(1_011, &["orders"]).is_err());
    }
}
