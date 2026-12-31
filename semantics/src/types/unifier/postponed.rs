use super::deferred_equality::DeferredEquality;
use crate::types::obligations::{Obligation, ObligationQueue};

#[derive(Default)]
pub(in crate::types) struct Postponed {
    obligations: ObligationQueue,
    equalities: Vec<DeferredEquality>,
}

impl Postponed {
    pub(in crate::types) fn obligations(&mut self) -> &mut ObligationQueue {
        &mut self.obligations
    }

    pub(in crate::types) fn equalities(&mut self) -> &mut Vec<DeferredEquality> {
        &mut self.equalities
    }

    pub(super) fn open_equalities(&self) -> &[DeferredEquality] {
        &self.equalities
    }

    pub(super) fn require(&mut self, obligation: Obligation) {
        self.obligations.defer(obligation);
    }

    pub(super) fn equate_later(&mut self, equality: DeferredEquality) {
        if !self.equalities.contains(&equality) {
            self.equalities.push(equality);
        }
    }
}
