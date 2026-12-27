use rustc_hash::FxHashSet;

use super::declaration_key::DeclarationKey;
use super::program_run::ProgramRun;
use super::trial_candidate::TrialCandidate;
use crate::core::BindingId;
use crate::expand::Program;

pub struct KeyedCandidates<Candidate> {
    keyed: Vec<(Candidate, DeclarationKey)>,
}

impl<Candidate: TrialCandidate> KeyedCandidates<Candidate> {
    pub fn new(candidates: Vec<Candidate>, program: &Program, run: &impl ProgramRun) -> Self {
        let keyed = candidates
            .into_iter()
            .map(|candidate| {
                let key = Self::key(&candidate, program, run);
                (candidate, key)
            })
            .collect();
        Self { keyed }
    }

    fn key(candidate: &Candidate, program: &Program, run: &impl ProgramRun) -> DeclarationKey {
        let name = program.bindings.get(candidate.binding()).name().to_string();
        match run.source_path(candidate.span().source()) {
            Some(file) => DeclarationKey::InFile(file, name),
            None => DeclarationKey::InModule(candidate.module().clone(), name),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &(Candidate, DeclarationKey)> {
        self.keyed.iter()
    }

    pub fn without(self, refused: &FxHashSet<DeclarationKey>) -> Self {
        let mut keyed = self.keyed;
        keyed.retain(|(_, key)| !refused.contains(key));
        Self { keyed }
    }

    pub fn bound_to(&self, bindings: &[BindingId]) -> Vec<&Candidate> {
        self.iter()
            .map(|(candidate, _)| candidate)
            .filter(|candidate| bindings.contains(&candidate.binding()))
            .collect()
    }

    pub fn tried_among(&self, tried: &[DeclarationKey]) -> Vec<BindingId> {
        self.iter()
            .filter(|(_, key)| tried.contains(key))
            .map(|(candidate, _)| candidate.binding())
            .collect()
    }
}
