use rustc_hash::FxHashSet;

use super::closure_passes::ClosurePasses;
use super::moved_capture::MovedCapture;
use super::moved_captures::MovedCaptures;
use super::owned_bindings::OwnedBindings;
use super::owned_closures::OwnedClosures;
use crate::core::BindingId;
use crate::types::{
    ClosureKind, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedPattern,
    TypedStructExpr,
};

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

    pub(super) fn record(
        &mut self,
        binding: BindingId,
        value: &TypedExpr,
        captures: MovedCaptures,
    ) {
        match self.kind_of(value) {
            Some(ClosureKind::Fn) => self.copied.insert(binding),
            Some(ClosureKind::FnOnce) => self.once.insert(binding),
            _ => false,
        };
        self.passes.record(binding, value);
        OwnedClosures::new(captures, &mut self.owned).record(binding, value);
    }

    pub(super) fn record_taken(&mut self, pattern: &TypedPattern) {
        for binder in pattern.binders() {
            if Self::kind_of_taken_value(&binder.ty) == Some(ClosureKind::FnOnce) {
                self.once.insert(binder.binding);
            }
        }
    }

    pub(super) fn is_moved_by_call(&self, callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.is_once(*binding),
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                Self::kind_of_taken_value(&callee.ty) == Some(ClosureKind::FnOnce)
            }
            _ => false,
        }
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

    pub(super) fn moved_into<'l>(
        &self,
        closure: &'l TypedLambda,
        captures: MovedCaptures,
    ) -> Vec<MovedCapture<'l>> {
        captures.when_made(closure, &self.owned)
    }

    pub(super) fn is_copied(&self, binding: BindingId) -> bool {
        self.copied.contains(&binding) && !self.owned.is_owned(binding)
    }

    fn is_once(&self, binding: BindingId) -> bool {
        self.once.contains(&binding)
    }

    fn kind_of(&self, value: &TypedExpr) -> Option<ClosureKind> {
        match &value.kind {
            TypedExprKind::Fn(lambda) => Some(lambda.kind),
            TypedExprKind::Leaf(TypedLeaf::Global(_, _) | TypedLeaf::Rust(_)) => {
                matches!(value.ty, Type::Function(..)).then_some(ClosureKind::Fn)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(aliased)) => self.kind_of_alias(*aliased),
            _ if self.moves_an_owned_closure(value) => Some(ClosureKind::FnOnce),
            _ => Self::kind_of_taken_value(&value.ty),
        }
    }

    fn moves_an_owned_closure(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Fn(closure) => {
                closure.kind == ClosureKind::FnOnce
                    && (closure.facts.moved_capture_bindings().into_iter())
                        .any(|captured| self.owned.is_owned(captured))
            }
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.moves_an_owned_closure(result))
            }
            _ => false,
        }
    }

    fn kind_of_alias(&self, aliased: BindingId) -> Option<ClosureKind> {
        if self.is_copied(aliased) {
            Some(ClosureKind::Fn)
        } else if self.is_once(aliased) {
            Some(ClosureKind::FnOnce)
        } else {
            None
        }
    }

    fn kind_of_taken_value(ty: &Type) -> Option<ClosureKind> {
        match ty {
            Type::Function(ClosureKind::FnOnce, _, _) => Some(ClosureKind::FnOnce),
            _ => None,
        }
    }
}
