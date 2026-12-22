use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{ClosureKind, Type, TypedPattern};

#[derive(Default)]
pub(super) struct BoundClosureKinds {
    copied: FxHashSet<BindingId>,
    once: FxHashSet<BindingId>,
}

impl BoundClosureKinds {
    pub(super) fn of_taken_value(ty: &Type) -> Option<ClosureKind> {
        match ty {
            Type::Function(ClosureKind::FnOnce, _, _) => Some(ClosureKind::FnOnce),
            _ => None,
        }
    }

    pub(super) fn record(&mut self, binding: BindingId, kind: Option<ClosureKind>) {
        match kind {
            Some(ClosureKind::Fn) => self.copied.insert(binding),
            Some(ClosureKind::FnOnce) => self.once.insert(binding),
            _ => false,
        };
    }

    pub(super) fn record_taken(&mut self, pattern: &TypedPattern) {
        for binder in pattern.binders() {
            self.record(binder.binding, Self::of_taken_value(&binder.ty));
        }
    }

    pub(super) fn kind_of(&self, binding: BindingId) -> Option<ClosureKind> {
        if self.is_copied(binding) {
            Some(ClosureKind::Fn)
        } else if self.is_once(binding) {
            Some(ClosureKind::FnOnce)
        } else {
            None
        }
    }

    pub(super) fn is_copied(&self, binding: BindingId) -> bool {
        self.copied.contains(&binding)
    }

    pub(super) fn is_once(&self, binding: BindingId) -> bool {
        self.once.contains(&binding)
    }
}
