use rustc_hash::{FxHashMap, FxHashSet};

use super::closure_parts::ClosureParts;
use super::copied_closures::CopiedClosures;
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
    copied: CopiedClosures,
    once: FxHashSet<BindingId>,
    results: OpaqueResults,
}

impl ClosureHolders {
    pub fn bind_hidden(
        &mut self,
        binding: BindingId,
        value: &TypedExpr,
        rules: &LoanRules<'_>,
    ) -> Option<HiddenValues> {
        let hidden = self.hidden_in(value, rules)?;
        self.hidden.insert(binding, hidden);
        Some(hidden)
    }

    pub fn results(&mut self) -> &mut OpaqueResults {
        &mut self.results
    }

    pub fn copied(&mut self) -> &mut CopiedClosures {
        &mut self.copied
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

    fn hidden_from(&self, binding: BindingId) -> Option<HiddenValues> {
        self.hidden.get(&binding).copied()
    }

    pub fn hidden_in(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> Option<HiddenValues> {
        if value.ty.is_reference() || !rules.borrow_holding_types().can_keep_a_closure(&value.ty) {
            return None;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.hidden_from(*binding),
            TypedExprKind::Leaf(_) => None,
            TypedExprKind::Fn(closure) => self.moved_into(closure, rules),
            TypedExprKind::Control(control) => self.hidden_in_any(control.results(), rules),
            _ => self.hidden_in_parts_of(value, rules),
        }
    }

    fn moved_into(&self, closure: &TypedLambda, rules: &LoanRules<'_>) -> Option<HiddenValues> {
        (ClosureParts::taken_by(closure, rules).iter())
            .filter(|part| {
                rules
                    .borrow_holding_types()
                    .can_keep_a_closure(&part.captured)
            })
            .filter_map(|part| self.hidden_from(part.place.root()))
            .reduce(HiddenValues::joined)
    }

    fn hidden_in_parts_of(&self, value: &TypedExpr, rules: &LoanRules<'_>) -> Option<HiddenValues> {
        PassedCall::of(value)
            .and_then(|call| rules.ties().closures_in_the_result_of(call.callee).hidden())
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
