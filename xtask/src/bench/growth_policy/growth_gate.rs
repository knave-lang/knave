use std::marker::PhantomData;

use super::accepted_programs::AcceptedPrograms;
use super::growth_subjects::GrowthSubjects;
use crate::bench::growth_change::GrowthChange;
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

    pub fn notes(&self) -> Vec<String> {
        let missing = self
            .missing()
            .into_iter()
            .map(|missing| self.accepted.note(&missing));
        let rises = self
            .rises()
            .into_iter()
            .map(|rise| self.accepted.note(&rise));
        missing.chain(rises).collect()
    }

    pub fn rises(&self) -> Vec<GrowthChange<'a>> {
        let changes = self
            .program_pairs()
            .flat_map(|(baseline, candidate)| S::changes_of(baseline, candidate))
            .collect();
        S::POLICY.rises_among(changes)
    }

    pub fn missing(&self) -> Vec<MissingSubject<'a>> {
        self.program_pairs()
            .flat_map(|(baseline, candidate)| S::missing_of(baseline, candidate))
            .collect()
    }

    fn program_pairs(&self) -> impl Iterator<Item = (&'a ProgramResult, &'a ProgramResult)> {
        let baseline = self.baseline;
        self.candidate
            .programs()
            .iter()
            .filter_map(|candidate| Some((baseline.find(&candidate.program)?, candidate)))
    }
}
