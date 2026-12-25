use rustc_hash::FxHashSet;

use super::loan_rules::LoanRules;
use super::opaque_results::OpaqueResults;
use crate::core::BindingId;
use crate::types::{
    ClosureKind, PassedCall, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

#[derive(Default)]
pub struct ClosureHolders {
    opaque: FxHashSet<BindingId>,
    copied: FxHashSet<BindingId>,
    once: FxHashSet<BindingId>,
    results: OpaqueResults,
}

impl ClosureHolders {
    pub fn bind_opaque(&mut self, binding: BindingId, value: &TypedExpr, rules: &LoanRules<'_>) {
        if self.are_opaque_in(value, rules) {
            self.opaque.insert(binding);
        }
    }

    pub fn results(&mut self) -> &mut OpaqueResults {
        &mut self.results
    }

    pub fn bind_copied(&mut self, binding: BindingId, value: &TypedExpr) {
        if self.is_copied(value) {
            self.copied.insert(binding);
        }
    }

    pub fn bind_once(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if self.is_called_once(value) || Self::is_once_type(&binder.ty) {
            self.once.insert(binder.binding);
        }
    }

    pub fn is_called_once(&self, callee: &TypedExpr) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) if self.once.contains(binding) => true,
            TypedExprKind::Fn(closure) => closure.kind == ClosureKind::FnOnce,
            _ => Self::is_once_type(&callee.ty),
        }
    }

    fn is_once_type(ty: &Type) -> bool {
        matches!(ty, Type::Function(ClosureKind::FnOnce, _, _))
    }

    pub fn are_opaque_from(&self, binding: BindingId) -> bool {
        self.opaque.contains(&binding)
    }

    pub fn are_copied_from(&self, binding: BindingId) -> bool {
        self.copied.contains(&binding)
    }

    fn is_copied(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.are_copied_from(*binding),
            TypedExprKind::Fn(closure) => {
                let facts = &closure.facts;
                !facts.is_move && facts.moved_captures.is_empty() && facts.changed_capture.is_none()
            }
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).all(|result| self.is_copied(result))
            }
            _ => false,
        }
    }

    fn are_opaque_in(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> bool {
        if value.ty.is_reference() || !rules.borrow_holding_types().can_keep_a_closure(&value.ty) {
            return false;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.are_opaque_from(*binding),
            TypedExprKind::Leaf(_) => false,
            TypedExprKind::Fn(closure) => self.are_moved_into(closure),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.are_opaque_in(result, rules))
            }
            _ => self.are_opaque_parts_of(value, rules),
        }
    }

    fn are_moved_into(&self, closure: &TypedLambda) -> bool {
        (closure.facts.moved_captures.iter()).any(|(capture, _)| self.are_opaque_from(*capture))
    }

    fn are_opaque_parts_of(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> bool {
        PassedCall::of(value).is_some_and(|call| rules.ties().makes_an_opaque_closure(call.callee))
            || (value.children().into_iter()).any(|part| self.are_opaque_in(part, rules))
    }
}
