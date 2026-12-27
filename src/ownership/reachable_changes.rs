use rustc_hash::FxHashSet;

use super::loans::BorrowHoldingTypes;
use super::place_origins::PlaceOrigins;
use super::subtree::Subtree;
use super::value_flows::ValueFlows;
use crate::core::BindingId;
use crate::types::{
    ClosureHolders, ReturnedValues, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ReachableChanges<'p, 'k> {
    flows: ValueFlows<'p>,
    holding: BorrowHoldingTypes<'k>,
    returned: ReturnedValues<'k>,
}

impl<'p, 'k> ReachableChanges<'p, 'k> {
    pub fn in_function(function: &'p TypedLambda, program: &'k TypedProgram) -> Self {
        Self {
            flows: ValueFlows::in_function(function),
            holding: BorrowHoldingTypes::new(program, ClosureHolders::KnownToHold),
            returned: ReturnedValues::new(program),
        }
    }

    pub fn made_by(
        &self,
        expressions: impl Iterator<Item = &'p TypedExpr>,
    ) -> FxHashSet<BindingId> {
        let mut changed = FxHashSet::default();
        let mut reached = FxHashSet::default();
        let mut pending: Vec<&TypedExpr> = expressions.collect();
        while let Some(next) = pending.pop() {
            for expr in Subtree::of(next) {
                changed.extend(PlaceOrigins::changed_by(expr));
                if let Some(holder) = self.holder(expr)
                    && reached.insert(holder)
                {
                    pending.extend(self.values_of(holder));
                }
            }
        }
        changed
    }

    fn values_of(&self, holder: BindingId) -> impl Iterator<Item = &'p TypedExpr> {
        self.flows
            .values_reaching(holder)
            .flat_map(|value| self.returned.of_value(value))
    }

    fn holder(&self, expr: &TypedExpr) -> Option<BindingId> {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) if self.holding.include(&expr.ty) => {
                Some(local)
            }
            _ => None,
        }
    }
}
