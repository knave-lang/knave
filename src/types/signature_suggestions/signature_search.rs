use rustc_hash::FxHashSet;

use super::one_type_choice::OneTypeChoice;
use super::pinned_signature::PinnedSignature;
use super::signature_judge::SignatureJudge;
use super::suggested_scheme::SuggestedScheme;
use super::type_combinations::TypeCombinations;
use crate::types::ty::GenericId;

pub(in crate::types) struct SignatureSearch<'u, 'a> {
    signature: PinnedSignature<'a>,
    choice: OneTypeChoice<'u, 'a>,
    judge: &'a dyn SignatureJudge,
}

impl<'u, 'a> SignatureSearch<'u, 'a> {
    const MAXIMUM_TRIALS: usize = 64;

    pub(super) fn new(
        signature: PinnedSignature<'a>,
        choice: OneTypeChoice<'u, 'a>,
        judge: &'a dyn SignatureJudge,
    ) -> Self {
        Self {
            signature,
            choice,
            judge,
        }
    }

    pub(super) fn best_keeping(&self, kept: &FxHashSet<GenericId>) -> SuggestedScheme {
        (self.fault_free_keeping(kept)).unwrap_or_else(|| self.preferred_keeping(kept))
    }

    pub(super) fn fault_free_keeping(
        &self,
        kept: &FxHashSet<GenericId>,
    ) -> Option<SuggestedScheme> {
        let types_in_order = (self.choice).types_in_order(|generic| !kept.contains(&generic));
        (TypeCombinations::new(types_in_order).take(Self::MAXIMUM_TRIALS))
            .map(|one_types| self.signature.giving(&one_types))
            .find(|suggested| !(self.judge).refuses(self.signature.function(), suggested))
    }

    fn preferred_keeping(&self, kept: &FxHashSet<GenericId>) -> SuggestedScheme {
        let preferred = (self.choice).preferred_types(|generic| !kept.contains(&generic));
        self.signature.giving(&preferred)
    }
}
