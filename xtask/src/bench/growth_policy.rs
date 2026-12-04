use super::growth_change::GrowthChange;
use super::growth_finding::GrowthFinding;
use super::missing_subject::MissingSubject;
use crate::failure::TaskFailure;

#[derive(Debug, PartialEq, Eq)]
pub struct GrowthPolicy {
    every_subject: &'static str,
    risen_subjects: &'static str,
    tolerance_percent: u64,
    trailer: &'static str,
    option: &'static str,
    missing_rule: MissingRule,
}

#[derive(Debug, PartialEq, Eq)]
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
        option: "--counters-accepted",
        missing_rule: MissingRule::Fails,
    };

    pub const INSTRUCTIONS: Self = Self {
        every_subject: "stage of any program",
        risen_subjects: "these stages' instruction counts",
        tolerance_percent: 1,
        trailer: "Instructions-Accepted:",
        option: "--instructions-accepted",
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
            "Fail when a {} rose more than {}%, unless `{}` names its program, as `{}` trailers do",
            self.every_subject, self.tolerance_percent, self.option, self.trailer
        )
    }

    pub fn trailer_accepts_missing(&self) -> bool {
        self.missing_rule == MissingRule::AcceptedByTrailer
    }

    pub fn rises_among<'a>(&self, changes: Vec<GrowthChange<'a>>) -> Vec<GrowthChange<'a>> {
        changes
            .into_iter()
            .filter(|change| change.exceeds(self.tolerance_percent))
            .collect()
    }

    pub fn verdict(
        &self,
        unaccepted_missing: &[&MissingSubject],
        unaccepted_rises: &[&GrowthChange],
    ) -> Result<String, TaskFailure> {
        if let Some(missing) = unaccepted_missing.first() {
            return Err(self.missing_failure(missing));
        }
        match unaccepted_rises.is_empty() {
            true => Ok(self.pass_line()),
            false => Err(self.rise_failure(unaccepted_rises)),
        }
    }

    fn missing_failure(&self, missing: &MissingSubject) -> TaskFailure {
        match self.missing_rule {
            MissingRule::Fails => TaskFailure::new(missing.to_string()),
            MissingRule::AcceptedByTrailer => TaskFailure::new(format!(
                "{missing}, and no `{}` trailer names the program",
                self.trailer
            )),
        }
    }

    fn pass_line(&self) -> String {
        format!(
            "No {} rose more than {}% outside the programs that `{}` trailers name.\n",
            self.every_subject, self.tolerance_percent, self.trailer
        )
    }

    fn rise_failure(&self, unaccepted: &[&GrowthChange]) -> TaskFailure {
        let list: String = unaccepted
            .iter()
            .map(|rise| format!("\n- {}", rise.describe()))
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
        fn verdict(after: u64) -> Result<String, String> {
            let changes = vec![
                GrowthChange::new("warehouse", "check", Change::new(1_000, after)),
                GrowthChange::new("orders", "check", Change::new(1_000, 1_000)),
            ];
            let policy = &GrowthPolicy::INSTRUCTIONS;
            let rises = policy.rises_among(changes);
            let unaccepted: Vec<&GrowthChange> = rises.iter().collect();
            policy
                .verdict(&[], &unaccepted)
                .map_err(|failure| failure.to_string())
        }
    }

    #[test]
    fn a_rise_of_exactly_the_tolerance_passes_with_the_pass_line() {
        assert_eq!(
            PolicyFixture::verdict(1_010).unwrap(),
            "No stage of any program rose more than 1% outside the programs that \
             `Instructions-Accepted:` trailers name.\n"
        );
    }

    #[test]
    fn a_rise_just_over_the_tolerance_fails_with_one_line_per_rise() {
        assert_eq!(
            PolicyFixture::verdict(1_011).unwrap_err(),
            "these stages' instruction counts rose more than 1%, and no `Instructions-Accepted:` \
             trailer names their program:\n- `warehouse` `check`: 1,000 to 1,011 (+1.10%)"
        );
    }

    #[test]
    fn names_the_option_and_the_trailer_that_accept_a_rise() {
        assert_eq!(
            GrowthPolicy::COUNTERS.command_about(),
            "Fail when a gated counter rose more than 1%, unless `--counters-accepted` names its \
             program, as `Counters-Accepted:` trailers do"
        );
    }
}
