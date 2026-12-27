use rustc_hash::FxHashMap;

use super::closure_parts::ClosureParts;
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::types::{
    HiddenValues, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub struct HidingLocals<'w> {
    rules: &'w LoanRules<'w>,
    hidden: FxHashMap<BindingId, HiddenValues>,
}

impl<'w> HidingLocals<'w> {
    pub fn new(rules: &'w LoanRules<'w>) -> Self {
        Self {
            rules,
            hidden: FxHashMap::default(),
        }
    }

    pub fn bind(&mut self, binding: BindingId, value: &TypedExpr) -> Option<HiddenValues> {
        let hidden = self.hidden_in(value)?;
        self.hidden.insert(binding, hidden);
        Some(hidden)
    }

    pub fn hidden_in(&self, value: &TypedExpr) -> Option<HiddenValues> {
        if value.ty.is_reference() || !self.can_keep_a_closure(&value.ty) {
            return None;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.hidden_from(*binding),
            TypedExprKind::Leaf(_) => None,
            TypedExprKind::Fn(closure) => self.moved_into(closure),
            TypedExprKind::Control(control) => self.hidden_in_any(control.results()),
            _ => self.hidden_in_parts_of(value),
        }
    }

    fn moved_into(&self, closure: &TypedLambda) -> Option<HiddenValues> {
        (ClosureParts::taken_by(closure, self.rules).iter())
            .filter(|part| self.can_keep_a_closure(part.captured()))
            .filter_map(|part| self.hidden_from(part.place().root()))
            .reduce(HiddenValues::joined)
    }

    fn hidden_in_parts_of(&self, value: &TypedExpr) -> Option<HiddenValues> {
        let ties = self.rules.ties();
        PassedCall::of(value)
            .and_then(|call| ties.closures_in_the_result_of(call.callee).hidden())
            .or_else(|| self.hidden_in_any(value.children()))
    }

    fn hidden_in_any(&self, values: Vec<&TypedExpr>) -> Option<HiddenValues> {
        (values.into_iter())
            .filter_map(|value| self.hidden_in(value))
            .reduce(HiddenValues::joined)
    }

    fn hidden_from(&self, binding: BindingId) -> Option<HiddenValues> {
        self.hidden.get(&binding).copied()
    }

    fn can_keep_a_closure(&self, ty: &Type) -> bool {
        self.rules.borrow_holding_types().can_keep_a_closure(ty)
    }
}
