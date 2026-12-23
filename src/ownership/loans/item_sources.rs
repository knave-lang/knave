use rustc_hash::FxHashSet;

use super::expression_walk::ExpressionWalk;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr};

pub struct ItemSources<'c, 'w> {
    walk: &'c dyn ExpressionWalk<'w>,
}

impl<'c, 'w> ItemSources<'c, 'w> {
    pub fn of_an_iterator_from(
        callee: &TypedExpr,
        walk: &'c dyn ExpressionWalk<'w>,
    ) -> Option<Self> {
        let Type::Function(_, _, result) = &callee.ty else {
            return None;
        };
        let returns_an_iterator = walk.rules().borrow_holding_types().is_iterator(result);
        returns_an_iterator.then_some(Self { walk })
    }

    pub fn of_closure(&self, closure: &'w TypedExpr) -> Option<FxHashSet<BindingId>> {
        let Type::Function(_, _, result) = closure.ty.referent() else {
            return None;
        };
        if !(self.walk.rules().borrow_holding_types()).include(result) {
            return Some(FxHashSet::default());
        }
        let facts = self.walk.facts_apart(closure.lambda_value()?);
        Some(facts.origins().returned_roots())
    }
}
