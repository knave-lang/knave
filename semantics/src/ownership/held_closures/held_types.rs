use rustc_hash::FxHashMap;

use super::held_closure_kinds::HeldClosureKinds;
use crate::core::BindingId;
use crate::types::{ClosureKind, Type};

#[derive(Clone, Default, PartialEq)]
pub(in crate::ownership) struct HeldTypes {
    stronger_than_fn: FxHashMap<BindingId, Type>,
}

impl HeldTypes {
    pub(in crate::ownership) fn record(&mut self, binding: BindingId, ty: Type) {
        if HeldClosureKinds::of(&ty).are_callable_again() {
            self.stronger_than_fn.remove(&binding);
        } else {
            self.stronger_than_fn.insert(binding, ty);
        }
    }

    pub(in crate::ownership) fn get(&self, binding: BindingId) -> Option<&Type> {
        self.stronger_than_fn.get(&binding)
    }

    pub(in crate::ownership) fn kind(&self, binding: BindingId) -> ClosureKind {
        self.get(binding)
            .map_or(ClosureKind::Fn, HeldClosureKinds::outermost)
    }

    pub(in crate::ownership) fn clear(&mut self) {
        self.stronger_than_fn.clear();
    }
}
