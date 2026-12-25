use rustc_hash::FxHashMap;

use super::fixity::Fixity;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct UnvisitedLocals {
    fixities: FxHashMap<BindingId, Fixity>,
}

impl UnvisitedLocals {
    pub(super) fn expect(&mut self, local: BindingId, fixity: Fixity) {
        self.fixities.insert(local, fixity);
    }

    pub(super) fn visit(&mut self, local: BindingId) {
        self.fixities.remove(&local);
    }

    pub(super) fn fixity_of(&self, local: BindingId) -> Option<Fixity> {
        self.fixities.get(&local).copied()
    }
}
