use rustc_hash::FxHashMap;

use super::fixity::Fixity;
use super::need::Settling;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct UntypedLocals {
    fixities: FxHashMap<BindingId, Fixity>,
}

impl UntypedLocals {
    pub(super) fn hold(&mut self, local: BindingId, fixity: Fixity) {
        self.fixities.insert(local, fixity);
    }

    pub(super) fn receive(&mut self, local: BindingId, settling: Settling) {
        match settling {
            Settling::Settled => {
                self.fixities.remove(&local);
            }
            Settling::Literal => {
                (self.fixities.entry(local)).and_modify(|fixity| *fixity = Fixity::FallbackLiteral);
            }
            _ => {}
        }
    }

    pub(super) fn fixity_of(&self, local: BindingId) -> Option<Fixity> {
        self.fixities.get(&local).copied()
    }
}
