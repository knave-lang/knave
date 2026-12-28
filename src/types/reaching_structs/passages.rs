use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::function_uses::NamedUse;
use crate::types::ty::{GenericId, Type};

pub(in crate::types) type ReachedStruct = (BindingId, Vec<Type>);

#[derive(Default)]
pub(in crate::types) struct Passages {
    pub(in crate::types) fixing: Vec<(ReachedStruct, NamedUse)>,
    pub(in crate::types) relaying: Vec<NamedUse>,
    pub(in crate::types) passed_on_by: FxHashSet<(BindingId, GenericId)>,
}

impl Passages {
    pub(in crate::types) fn add(&mut self, others: Self) {
        self.fixing.extend(others.fixing);
        self.relaying.extend(others.relaying);
        self.passed_on_by.extend(others.passed_on_by);
    }
}
