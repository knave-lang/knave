use rustc_hash::FxHashSet;

use super::closure_passes::ClosurePasses;
use super::owned_bindings::OwnedBindings;
use crate::core::BindingId;
use crate::types::{ClosureKind, Type, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct BoundClosureKinds<'a> {
    copied: FxHashSet<BindingId>,
    once: FxHashSet<BindingId>,
    owned: OwnedBindings<'a>,
    passes: ClosurePasses<'a>,
}

impl<'a> BoundClosureKinds<'a> {
    pub(super) fn new(owned: OwnedBindings<'a>, passes: ClosurePasses<'a>) -> Self {
        Self {
            copied: FxHashSet::default(),
            once: FxHashSet::default(),
            owned,
            passes,
        }
    }

    pub(super) fn of_call_result(ty: &Type) -> Option<ClosureKind> {
        match ty {
            Type::Function(ClosureKind::FnOnce, _, _) => Some(ClosureKind::FnOnce),
            _ => None,
        }
    }

    pub(super) fn record(
        &mut self,
        binding: BindingId,
        kind: Option<ClosureKind>,
        value: &TypedExpr,
    ) {
        self.passes.record(binding, value);
        match kind {
            Some(ClosureKind::Fn) => self.copied.insert(binding),
            Some(ClosureKind::FnOnce) => self.once.insert(binding),
            _ => false,
        };
    }

    pub(super) fn may_lend(
        &self,
        argument: &TypedExpr,
        callee: &TypedExpr,
        position: usize,
    ) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = argument.kind else {
            return false;
        };
        self.copied.contains(&closure) && self.passes.may_lend(callee, position)
    }

    pub(super) fn owned(&self) -> &OwnedBindings<'a> {
        &self.owned
    }

    pub(super) fn owned_mut(&mut self) -> &mut OwnedBindings<'a> {
        &mut self.owned
    }

    pub(super) fn kind_of(&self, binding: BindingId) -> Option<ClosureKind> {
        if self.is_copied(binding) {
            Some(ClosureKind::Fn)
        } else if self.once.contains(&binding) {
            Some(ClosureKind::FnOnce)
        } else {
            None
        }
    }

    fn is_copied(&self, binding: BindingId) -> bool {
        self.copied.contains(&binding) && !self.owned.is_owned(binding)
    }
}
