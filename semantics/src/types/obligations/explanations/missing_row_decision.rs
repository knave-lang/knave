use super::open_item_search::OpenItemSearch;
use crate::types::obligations::ObligationPass;
use crate::types::ty::{Bound, Type};
use crate::types::unification::Unifier;

pub(in crate::types) struct MissingRowDecision<'u> {
    unifier: &'u Unifier,
    pass: ObligationPass,
}

impl<'u> MissingRowDecision<'u> {
    pub(in crate::types) fn new(unifier: &'u Unifier, pass: ObligationPass) -> Self {
        Self { unifier, pass }
    }

    pub(in crate::types) fn is_final(&self, bound: &Bound, implementor: &Type) -> bool {
        !implementor.has_vars() && !self.waits_for_item(bound)
    }

    fn waits_for_item(&self, bound: &Bound) -> bool {
        matches!(self.pass, ObligationPass::Deferring)
            && OpenItemSearch::new(self.unifier).variable(bound).is_some()
    }
}
