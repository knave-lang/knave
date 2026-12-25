use rustc_hash::FxHashSet;

use super::demand::Settling;
use crate::core::BindingId;
use crate::types::TypedLeaf;

#[derive(Default)]
pub(super) struct LiteralLocals {
    locals: FxHashSet<BindingId>,
}

impl LiteralLocals {
    pub(super) fn hold(&mut self, local: BindingId) {
        self.locals.insert(local);
    }

    pub(super) fn settle(&mut self, leaf: &TypedLeaf, settling: Settling) {
        if let TypedLeaf::Local(local) = leaf
            && settling == Settling::Settled
        {
            self.locals.remove(local);
        }
    }

    pub(super) fn contain(&self, local: BindingId) -> bool {
        self.locals.contains(&local)
    }
}
