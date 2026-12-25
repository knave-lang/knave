use rustc_hash::FxHashSet;

use super::store_target::StoreTarget;
use crate::core::BindingId;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct KeptStores {
    locals: FxHashSet<BindingId>,
    reach_elsewhere: bool,
}

impl KeptStores {
    pub fn add(&mut self, target: StoreTarget<'_>) {
        match target {
            StoreTarget::Local(local, _) => {
                self.locals.insert(local);
            }
            StoreTarget::Through(_) | StoreTarget::Elsewhere => self.reach_elsewhere = true,
        }
    }

    pub fn absorb(&mut self, other: Self) {
        self.locals.extend(other.locals);
        self.reach_elsewhere |= other.reach_elsewhere;
    }

    pub fn drop_locals(&mut self, is_dropped: impl Fn(BindingId) -> bool) {
        self.locals.retain(|local| !is_dropped(*local));
    }

    pub fn are_empty(&self) -> bool {
        self.locals.is_empty() && !self.reach_elsewhere
    }
}
