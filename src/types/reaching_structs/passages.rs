use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::function_uses::NamedUse;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) type ReachedStruct = (BindingId, Vec<Type>);

#[derive(Default)]
pub(in crate::types) struct Passages {
    pub(in crate::types) fixing: Vec<(ReachedStruct, NamedUse)>,
    pub(in crate::types) passed_on_by: FxHashSet<(BindingId, GenericId)>,
}

impl Passages {
    pub(super) fn record(&mut self, passed: &Type, passed_by: NamedUse) {
        if let Type::Named(owner, arguments) = Unborrowed::of(passed) {
            let fixed = (*owner, arguments.clone());
            self.fixing.push((fixed, passed_by));
        }
    }

    pub(in crate::types) fn add(&mut self, others: Self) {
        self.fixing.extend(others.fixing);
        self.passed_on_by.extend(others.passed_on_by);
    }
}
