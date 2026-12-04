use super::accepted_programs::AcceptedPrograms;
use super::growth_change::GrowthChange;
use super::growth_policy::GrowthPolicy;
use super::missing_subject::MissingSubject;
use super::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub trait GrowthGate<'a> {
    fn policy(&self) -> &'static GrowthPolicy;

    fn compared_results(&self) -> [&'a ResultSet; 2];

    fn changes_of(
        &self,
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<GrowthChange<'a>>;

    fn missing_of(
        &self,
        baseline: &'a ProgramResult,
        candidate: &'a ProgramResult,
    ) -> Vec<MissingSubject<'a>>;

    fn check(&self, accepted: &AcceptedPrograms) -> Result<String, TaskFailure> {
        let policy = self.policy();
        let unexcused = self
            .missing()
            .into_iter()
            .find(|missing| !policy.excuses(missing, accepted));
        match unexcused {
            Some(missing) => Err(policy.missing_failure(&missing)),
            None => policy.verdict(self.rises(), accepted),
        }
    }

    fn rises(&self) -> Vec<GrowthChange<'a>> {
        let changes = self
            .program_pairs()
            .into_iter()
            .flat_map(|(baseline, candidate)| self.changes_of(baseline, candidate))
            .collect();
        self.policy().rises_among(changes)
    }

    fn missing(&self) -> Vec<MissingSubject<'a>> {
        self.program_pairs()
            .into_iter()
            .flat_map(|(baseline, candidate)| self.missing_of(baseline, candidate))
            .collect()
    }

    fn program_pairs(&self) -> Vec<(&'a ProgramResult, &'a ProgramResult)> {
        let [baseline, candidate] = self.compared_results();
        candidate
            .programs()
            .iter()
            .filter_map(|candidate| Some((baseline.find(&candidate.program)?, candidate)))
            .collect()
    }
}
