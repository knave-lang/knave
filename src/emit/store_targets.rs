use rustc_hash::{FxHashMap, FxHashSet};

use super::store_target::StoreTarget;
use crate::core::BindingId;
use crate::types::Type;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct StoreTargets {
    locals: FxHashMap<BindingId, Type>,
    references: FxHashSet<BindingId>,
    reach_elsewhere: bool,
}

impl StoreTargets {
    pub fn add(&mut self, target: StoreTarget<'_>) {
        match target {
            StoreTarget::Local(local, ty) => {
                self.locals.insert(local, ty.clone());
            }
            StoreTarget::Through(reference) => {
                self.references.insert(reference);
            }
            StoreTarget::Elsewhere => self.reach_elsewhere = true,
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = StoreTarget<'_>> {
        let locals = (self.locals.iter()).map(|(local, ty)| StoreTarget::Local(*local, ty));
        let references = (self.references.iter()).map(|local| StoreTarget::Through(*local));
        (locals.chain(references)).chain(self.reach_elsewhere.then_some(StoreTarget::Elsewhere))
    }
}

impl<'e> Extend<StoreTarget<'e>> for StoreTargets {
    fn extend<Targets: IntoIterator<Item = StoreTarget<'e>>>(&mut self, targets: Targets) {
        (targets.into_iter()).for_each(|target| self.add(target));
    }
}
