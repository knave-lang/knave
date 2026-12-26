use rustc_hash::{FxHashMap, FxHashSet};

use super::loan_rules::LoanRules;
use super::opaque_results::OpaqueResults;
use crate::core::BindingId;
use crate::types::{
    ClosureKind, HiddenValues, PassedCall, Type, TypedBinder, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf,
};

#[derive(Default)]
pub struct ClosureHolders {
    hidden: FxHashMap<BindingId, HiddenValues>,
    copied: FxHashSet<BindingId>,
    once: FxHashSet<BindingId>,
    results: OpaqueResults,
}

impl ClosureHolders {
    pub fn bind_hidden(&mut self, binding: BindingId, value: &TypedExpr, rules: &LoanRules<'_>) {
        if let Some(hidden) = self.hidden_in(value, rules) {
            self.hidden.insert(binding, hidden);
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

    pub fn hidden_from(&self, binding: BindingId) -> Option<HiddenValues> {
        self.hidden.get(&binding).copied()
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

    fn hidden_in(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> Option<HiddenValues> {
        if value.ty.is_reference() || !rules.borrow_holding_types().can_keep_a_closure(&value.ty) {
            return None;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.hidden_from(*binding),
            TypedExprKind::Leaf(_) => None,
            TypedExprKind::Fn(closure) => self.moved_into(closure),
            TypedExprKind::Control(control) => self.hidden_in_any(control.results(), rules),
            _ => self.hidden_in_parts_of(value, rules),
        }
    }

    fn moved_into(&self, closure: &TypedLambda) -> Option<HiddenValues> {
        (closure.facts.moved_captures.iter())
            .filter_map(|(capture, _)| self.hidden_from(*capture))
            .reduce(HiddenValues::joined)
    }

    fn hidden_in_parts_of(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> Option<HiddenValues> {
        PassedCall::of(value)
            .and_then(|call| rules.ties().hidden_in_the_result_of(call.callee))
            .or_else(|| self.hidden_in_any(value.children(), rules))
    }

    fn hidden_in_any(
        &self,
        values: Vec<&TypedExpr>,
        rules: &LoanRules<'_>,
    ) -> Option<HiddenValues> {
        (values.into_iter())
            .filter_map(|value| self.hidden_in(value, rules))
            .reduce(HiddenValues::joined)
    }
}
