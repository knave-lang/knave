use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{ClosureKind, Type};

#[derive(Default)]
pub(super) struct BoundClosureKinds {
    copied: FxHashSet<BindingId>,
    once: FxHashSet<BindingId>,
    owned: FxHashSet<BindingId>,
}

impl BoundClosureKinds {
    pub(super) fn of_call_result(ty: &Type) -> Option<ClosureKind> {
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

    pub(super) fn record_owned(&mut self, binding: BindingId) {
        self.copied.remove(&binding);
        self.owned.insert(binding);
    }

    pub(super) fn is_owned(&self, binding: BindingId) -> bool {
        self.owned.contains(&binding)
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
