use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::function_uses::NamedUse;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) type ReachedStruct = (BindingId, Vec<Type>);

#[derive(Default)]
pub(in crate::types) struct Passages {
    pub(in crate::types) fixing: Vec<(ReachedStruct, NamedUse)>,
    pub(in crate::types) relaying: Vec<NamedUse>,
    pub(in crate::types) passed_on_by: FxHashSet<(BindingId, GenericId)>,
}

impl Passages {
    pub(super) fn record(&mut self, passed: &Type, passed_by: NamedUse) {
        match Unborrowed::of(passed) {
            Type::Named(owner, arguments) => {
                let fixed = (*owner, arguments.clone());
                self.fixing.push((fixed, passed_by));
            }
            Type::Generic(_) => self.relaying.push(passed_by),
            _ => {}
        }
    }

    pub(in crate::types) fn add(&mut self, others: Self) {
        self.fixing.extend(others.fixing);
        self.relaying.extend(others.relaying);
        self.passed_on_by.extend(others.passed_on_by);
    }
}
