use std::marker::PhantomData;

use super::accepted_programs::AcceptedPrograms;
use super::growth_subjects::GrowthSubjects;
use crate::bench::growth_change::GrowthChange;
use crate::bench::growth_finding::GrowthFinding;
use crate::bench::missing_subject::MissingSubject;
use crate::bench::reference::Reference;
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

    pub fn notes(&self, reference: Reference) -> Vec<String> {
        let missing = self
            .missing()
            .into_iter()
            .map(|missing| self.note(reference, &missing));
        let rises = self
            .rises()
            .into_iter()
            .map(|rise| self.note(reference, &rise));
        missing.chain(rises).collect()
    }

    fn note(&self, reference: Reference, finding: &impl GrowthFinding) -> String {
        match reference {
            Reference::Base => self.accepted.note(finding),
            Reference::AcceptedBaseline => finding.describe(),
        }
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
