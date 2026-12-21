use super::declaration_key::DeclarationKey;
use super::program_run::ProgramRun;
use super::trial_candidate::TrialCandidate;
use crate::core::BindingId;
use crate::expand::Program;

pub struct KeyedCandidates<Candidate> {
    candidates: Vec<Candidate>,
    keys: Vec<DeclarationKey>,
}

impl<Candidate: TrialCandidate> KeyedCandidates<Candidate> {
    pub fn new(candidates: Vec<Candidate>, program: &Program, run: &impl ProgramRun) -> Self {
        let keys = candidates
            .iter()
            .map(|candidate| Self::key(candidate, program, run))
            .collect();
        Self { candidates, keys }
    }

    fn key(candidate: &Candidate, program: &Program, run: &impl ProgramRun) -> DeclarationKey {
        let name = program.bindings.get(candidate.binding()).name().to_string();
        match run.source_path(candidate.span().source()) {
            Some(file) => DeclarationKey::InFile(file, name),
            None => DeclarationKey::InModule(candidate.module().clone(), name),
        }
    }

    pub fn candidates(&self) -> &[Candidate] {
        &self.candidates
    }

    pub fn keyed(&self) -> impl Iterator<Item = (&Candidate, &DeclarationKey)> {
        self.candidates.iter().zip(&self.keys)
    }

    pub fn tried_among(&self, tried: &[DeclarationKey]) -> Vec<BindingId> {
        self.keyed()
            .filter(|(_, key)| tried.contains(key))
            .map(|(candidate, _)| candidate.binding())
            .collect()
    }
}
