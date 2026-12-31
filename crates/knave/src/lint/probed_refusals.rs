use rustc_hash::FxHashSet;

use super::declaration_key::DeclarationKey;
use super::function_declaration::FunctionDeclaration;
use super::keyed_candidates::KeyedCandidates;
use super::linted_program::LintedProgram;
use super::program_run::ProgramRun;
use super::trial_candidate::TrialCandidate;
use crate::core::BindingId;

#[derive(Default)]
pub struct ProbedRefusals {
    refused: FxHashSet<DeclarationKey>,
}

impl ProbedRefusals {
    pub fn of(
        run: &impl ProgramRun,
        programs: &[LintedProgram<'_>],
        keyed: &[KeyedCandidates<FunctionDeclaration>],
    ) -> Self {
        let mut refusals = Self::default();
        for (linted, keyed) in programs.iter().zip(keyed) {
            let probed = refusals.probed_among(keyed);
            if !probed.is_empty() {
                refusals.refuse(keyed, &run.failing_alone(linted.program, &probed));
            }
        }
        refusals
    }

    pub fn left_out_of(
        &self,
        keyed: Vec<KeyedCandidates<FunctionDeclaration>>,
    ) -> Vec<KeyedCandidates<FunctionDeclaration>> {
        keyed
            .into_iter()
            .map(|keyed| keyed.without(&self.refused))
            .collect()
    }

    fn probed_among(&self, keyed: &KeyedCandidates<FunctionDeclaration>) -> Vec<BindingId> {
        keyed
            .iter()
            .filter(|(candidate, key)| candidate.needs_a_trial() && !self.refused.contains(key))
            .map(|(candidate, _)| candidate.binding())
            .collect()
    }

    fn refuse(&mut self, keyed: &KeyedCandidates<FunctionDeclaration>, failing: &[BindingId]) {
        let refused = keyed
            .iter()
            .filter(|(candidate, _)| failing.contains(&candidate.binding()))
            .map(|(_, key)| key.clone());
        self.refused.extend(refused);
    }
}
