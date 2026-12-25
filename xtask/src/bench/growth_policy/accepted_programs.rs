use std::collections::BTreeSet;

use super::GrowthPolicy;
use crate::bench::growth_change::GrowthChange;
use crate::bench::growth_finding::GrowthFinding;
use crate::bench::missing_subject::MissingSubject;
use crate::failure::TaskFailure;

pub struct AcceptedPrograms {
    policy: &'static GrowthPolicy,
    programs: BTreeSet<String>,
}

impl AcceptedPrograms {
    pub(super) fn new(policy: &'static GrowthPolicy, programs: Vec<String>) -> Self {
        Self {
            policy,
            programs: programs.into_iter().collect(),
        }
    }

    pub(super) fn note(&self, finding: &impl GrowthFinding) -> String {
        let trailer = self.policy.trailer();
        match self.accepts(finding) {
            true => format!("{}, and `{trailer}` names the program", finding.describe()),
            false => format!(
                "{}, and no `{trailer}` trailer names the program",
                finding.describe()
            ),
        }
    }

    pub(super) fn verdict(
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

    fn accepts(&self, finding: &impl GrowthFinding) -> bool {
        self.programs.contains(finding.program())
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
        fn note(policy: &'static GrowthPolicy, accepted: &str) -> String {
            let rise = GrowthChange::new("warehouse", "check", Change::new(1_000, 2_000));
            AcceptedPrograms::new(policy, vec![accepted.to_string()]).note(&rise)
        }
    }

    #[test]
    fn notes_the_trailer_of_its_own_policy() {
        assert_eq!(
            AcceptedFixture::note(&GrowthPolicy::COUNTERS, "warehouse"),
            "`warehouse` `check`: 1,000 to 2,000 (+100.00%), and `Counters-Accepted:` names the \
             program"
        );
    }

    #[test]
    fn notes_that_no_trailer_of_its_policy_names_the_program() {
        assert_eq!(
            AcceptedFixture::note(&GrowthPolicy::INSTRUCTIONS, "orders"),
            "`warehouse` `check`: 1,000 to 2,000 (+100.00%), and no `Instructions-Accepted:` \
             trailer names the program"
        );
    }
}
