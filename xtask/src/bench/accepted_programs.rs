use std::collections::BTreeSet;

use super::growth_change::GrowthChange;
use super::growth_finding::GrowthFinding;
use super::growth_policy::GrowthPolicy;
use super::missing_subject::MissingSubject;
use crate::failure::TaskFailure;

#[derive(Debug, PartialEq, Eq)]
pub struct AcceptedPrograms {
    policy: &'static GrowthPolicy,
    programs: BTreeSet<String>,
}

impl AcceptedPrograms {
    pub fn new(policy: &'static GrowthPolicy, programs: impl IntoIterator<Item = String>) -> Self {
        Self {
            policy,
            programs: programs.into_iter().collect(),
        }
    }

    pub fn accepts(&self, finding: &impl GrowthFinding) -> bool {
        self.programs.contains(finding.program())
    }

    pub fn note(&self, finding: &impl GrowthFinding) -> String {
        let trailer = self.policy.trailer();
        match self.accepts(finding) {
            true => format!("{}, and `{trailer}` names the program", finding.describe()),
            false => format!(
                "{}, and no `{trailer}` trailer names the program",
                finding.describe()
            ),
        }
    }

    pub fn verdict(
        &self,
        missing: &[MissingSubject],
        rises: &[GrowthChange],
    ) -> Result<String, TaskFailure> {
        let unaccepted_missing: Vec<&MissingSubject> = missing
            .iter()
            .filter(|missing| !self.accepts_missing(missing))
            .collect();
        let unaccepted_rises: Vec<&GrowthChange> =
            rises.iter().filter(|rise| !self.accepts(*rise)).collect();
        self.policy.verdict(&unaccepted_missing, &unaccepted_rises)
    }

    fn accepts_missing(&self, missing: &MissingSubject) -> bool {
        self.policy.trailer_accepts_missing() && self.accepts(missing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::change::Change;

    struct AcceptedFixture;

    impl AcceptedFixture {
        fn programs(policy: &'static GrowthPolicy, programs: &[&str]) -> AcceptedPrograms {
            AcceptedPrograms::new(policy, programs.iter().map(|program| program.to_string()))
        }

        fn rise() -> GrowthChange<'static> {
            GrowthChange::new("warehouse", "check", Change::new(1_000, 2_000))
        }

        fn verdict_on_rise(accepted: &[&str]) -> Result<String, TaskFailure> {
            Self::programs(&GrowthPolicy::INSTRUCTIONS, accepted).verdict(&[], &[Self::rise()])
        }

        fn verdict_on_missing(
            policy: &'static GrowthPolicy,
            accepted: &[&str],
        ) -> Result<String, TaskFailure> {
            let missing = MissingSubject::new("warehouse", "check");
            Self::programs(policy, accepted).verdict(&[missing], &[])
        }
    }

    #[test]
    fn a_rise_of_an_accepted_program_passes() {
        assert!(AcceptedFixture::verdict_on_rise(&["warehouse"]).is_ok());
    }

    #[test]
    fn accepting_another_program_does_not_pass_a_rise() {
        assert!(AcceptedFixture::verdict_on_rise(&["orders"]).is_err());
    }

    #[test]
    fn an_instruction_trailer_accepts_a_missing_stage() {
        let verdict =
            AcceptedFixture::verdict_on_missing(&GrowthPolicy::INSTRUCTIONS, &["warehouse"]);
        assert!(verdict.is_ok());
    }

    #[test]
    fn a_counters_trailer_does_not_accept_a_missing_counter() {
        let verdict = AcceptedFixture::verdict_on_missing(&GrowthPolicy::COUNTERS, &["warehouse"]);
        assert_eq!(
            verdict.unwrap_err().to_string(),
            "the candidate has no `check` for `warehouse`, so its growth cannot be checked"
        );
    }

    #[test]
    fn a_missing_subject_fails_before_any_rise_is_judged() {
        let missing = MissingSubject::new("orders", "check");
        let verdict = AcceptedFixture::programs(&GrowthPolicy::INSTRUCTIONS, &[])
            .verdict(&[missing], &[AcceptedFixture::rise()]);
        assert!(verdict.unwrap_err().to_string().contains("`orders`"));
    }

    #[test]
    fn notes_the_trailer_of_its_own_policy() {
        let accepted = AcceptedFixture::programs(&GrowthPolicy::COUNTERS, &["warehouse"]);
        assert_eq!(
            accepted.note(&AcceptedFixture::rise()),
            "`warehouse` `check`: 1,000 to 2,000 (+100.00%), and `Counters-Accepted:` names the \
             program"
        );
    }

    #[test]
    fn notes_that_no_trailer_of_its_policy_names_the_program() {
        let accepted = AcceptedFixture::programs(&GrowthPolicy::INSTRUCTIONS, &["orders"]);
        assert_eq!(
            accepted.note(&AcceptedFixture::rise()),
            "`warehouse` `check`: 1,000 to 2,000 (+100.00%), and no `Instructions-Accepted:` \
             trailer names the program"
        );
    }
}
