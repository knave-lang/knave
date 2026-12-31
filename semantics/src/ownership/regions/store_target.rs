use super::crossed_references::CrossedReferences;
use super::store::Store;
use crate::core::BindingId;
use crate::types::{TypedAssignment, TypedExpr};

#[derive(Clone, Copy)]
pub(super) struct StoreTarget<'e> {
    expr: &'e TypedExpr,
    crossed_from_root: Option<(BindingId, usize)>,
}

impl<'e> StoreTarget<'e> {
    const REFERENCE_OF_AN_ALIASED_TARGET: usize = 1;

    pub(super) fn assigned(assignment: &'e TypedAssignment) -> Self {
        let expr = &assignment.place().value;
        Self {
            expr,
            crossed_from_root: CrossedReferences::by_assignment(assignment).counted_from_root(expr),
        }
    }

    pub(super) fn passed(expr: &'e TypedExpr, store: &Store) -> Self {
        let crossed = CrossedReferences::by_call(store, &expr.ty);
        Self {
            expr,
            crossed_from_root: crossed.counted_from_root(expr),
        }
    }

    pub(super) fn expr(&self) -> &'e TypedExpr {
        self.expr
    }

    pub(super) fn root(&self) -> Option<BindingId> {
        self.crossed_from_root.map(|(root, _)| root)
    }

    pub(super) fn is_held_by_the_body(&self) -> bool {
        matches!(self.crossed_from_root, Some((_, 0)))
    }

    pub(super) fn crossed_from(&self, target: BindingId) -> usize {
        match self.crossed_from_root {
            Some((root, crossed)) if root == target => crossed,
            _ => Self::REFERENCE_OF_AN_ALIASED_TARGET,
        }
    }
}
