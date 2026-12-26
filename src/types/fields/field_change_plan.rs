use rustc_hash::FxHashSet;

use crate::types::ty::{GenericId, Type};

#[derive(Clone, Default)]
pub struct FieldChangePlan {
    owners: FxHashSet<GenericId>,
    implementors: Vec<Type>,
}

impl FieldChangePlan {
    pub(in crate::types) fn of(owner: GenericId, implementors: Vec<Type>) -> Self {
        Self {
            owners: FxHashSet::from_iter([owner]),
            implementors,
        }
    }

    pub(in crate::types) fn join(&mut self, other: Self) {
        self.owners.extend(other.owners);
        for implementor in other.implementors {
            if !self.implementors.contains(&implementor) {
                self.implementors.push(implementor);
            }
        }
    }

    pub fn is_by(&self, owner: GenericId) -> bool {
        self.owners.contains(&owner)
    }

    pub fn implementors(&self) -> &[Type] {
        &self.implementors
    }
}
