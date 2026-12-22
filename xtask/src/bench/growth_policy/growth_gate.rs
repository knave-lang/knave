use super::GrowthPolicy;
use super::accepted_programs::AcceptedPrograms;
use crate::bench::growth_change::GrowthChange;
use crate::bench::missing_subject::MissingSubject;
use crate::bench::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub trait GrowthGate<'a> {
    const POLICY: &'static GrowthPolicy;

    fn compared_results(&self) -> [&'a ResultSet; 2];

    fn accepted(&self) -> &AcceptedPrograms;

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

    fn check(&self) -> Result<String, TaskFailure> {
        self.accepted().verdict(&self.missing(), &self.rises())
    }

    fn notes(&self) -> Vec<String> {
        let accepted = self.accepted();
        let missing = self
            .missing()
            .into_iter()
            .map(|missing| accepted.note(&missing));
        let rises = self.rises().into_iter().map(|rise| accepted.note(&rise));
        missing.chain(rises).collect()
    }

    fn rises(&self) -> Vec<GrowthChange<'a>> {
        self.program_pairs()
            .into_iter()
            .flat_map(|(baseline, candidate)| {
                let changes = self.changes_of(baseline, candidate);
                Self::POLICY.rises_among(changes, baseline.total_instructions())
            })
            .collect()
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
