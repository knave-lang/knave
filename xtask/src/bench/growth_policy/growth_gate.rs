use std::marker::PhantomData;

use super::accepted_programs::AcceptedPrograms;
use super::growth_subjects::GrowthSubjects;
use crate::bench::baseline_role::BaselineRole;
use crate::bench::growth_change::GrowthChange;
use crate::bench::growth_finding::GrowthFinding;
use crate::bench::missing_subject::MissingSubject;
use crate::bench::results::{ProgramResult, ResultSet};
use crate::failure::TaskFailure;

pub struct GrowthGate<'a, S> {
    baseline: &'a ResultSet,
    candidate: &'a ResultSet,
    accepted: AcceptedPrograms,
    subjects: PhantomData<S>,
}

impl<'a, S: GrowthSubjects> GrowthGate<'a, S> {
    pub fn new(baseline: &'a ResultSet, candidate: &'a ResultSet, accepted: Vec<String>) -> Self {
        Self {
            baseline,
            candidate,
            accepted: AcceptedPrograms::new(S::POLICY, accepted),
            subjects: PhantomData,
        }
    }

    pub fn check(&self) -> Result<String, TaskFailure> {
        match self.unchecked_reason() {
            Some(reason) => Ok(reason.to_string()),
            None => self.accepted.verdict(&self.missing(), &self.rises()),
        }
    }

    pub fn unchecked_reason(&self) -> Option<&'static str> {
        S::unchecked_reason(self.baseline)
    }

    pub fn notes(&self, role: BaselineRole) -> Vec<String> {
        self.findings()
            .iter()
            .map(|finding| match role {
                BaselineRole::Gated => self.accepted.note(finding.as_ref()),
                BaselineRole::Informational => finding.describe(),
            })
            .collect()
    }

    pub fn rises(&self) -> Vec<GrowthChange<'a>> {
        let changes = self
            .baseline_programs()
            .filter_map(|(baseline, candidate)| Some(S::changes_of(baseline, candidate?)))
            .flatten()
            .collect();
        S::POLICY.rises_among(changes)
    }

    pub fn missing(&self) -> Vec<MissingSubject<'a>> {
        self.baseline_programs()
            .flat_map(|(baseline, candidate)| S::missing_of(baseline, candidate))
            .collect()
    }

    fn findings(&self) -> Vec<Box<dyn GrowthFinding + 'a>> {
        let missing = self.missing().into_iter().map(Self::boxed);
        let rises = self.rises().into_iter().map(Self::boxed);
        missing.chain(rises).collect()
    }

    fn boxed(finding: impl GrowthFinding + 'a) -> Box<dyn GrowthFinding + 'a> {
        Box::new(finding)
    }

    fn baseline_programs(
        &self,
    ) -> impl Iterator<Item = (&'a ProgramResult, Option<&'a ProgramResult>)> {
        let candidate = self.candidate;
        self.baseline
            .programs()
            .iter()
            .map(|baseline| (baseline, candidate.find(&baseline.program)))
    }
}
