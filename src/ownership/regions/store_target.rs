use super::crossed_references::CrossedReferences;
use super::place_path::PlacePath;
use super::store::Store;
use crate::core::BindingId;
use crate::types::{TypedAssignment, TypedExpr};

#[derive(Clone)]
pub(super) struct StoreTarget<'e> {
    expr: &'e TypedExpr,
    replaced_part: Option<PlacePath>,
    crossed_from_root: Option<(BindingId, usize)>,
}

impl<'e> StoreTarget<'e> {
    const REFERENCE_OF_AN_ALIASED_TARGET: usize = 1;

    pub(super) fn assigned(assignment: &'e TypedAssignment) -> Self {
        let expr = &assignment.place().value;
        Self {
            expr,
            replaced_part: (assignment.path.is_the_whole_place()).then(PlacePath::default),
            crossed_from_root: CrossedReferences::by_assignment(assignment).counted_from_root(expr),
        }
    }

    pub(super) fn passed(expr: &'e TypedExpr, store: &Store) -> Self {
        let crossed = CrossedReferences::by_call(store, &expr.ty);
        Self {
            expr,
            replaced_part: None,
            crossed_from_root: crossed.counted_from_root(expr),
        }
    }

    pub(super) fn expr(&self) -> &'e TypedExpr {
        self.expr
    }

    pub(super) fn replaced_whole(self) -> Self {
        Self {
            replaced_part: Some(PlacePath::default()),
            ..self
        }
    }

    pub(super) fn replaced_part(&self) -> Option<&PlacePath> {
        self.replaced_part.as_ref()
    }

    pub(super) fn crossed_from(&self, target: BindingId) -> usize {
        match self.crossed_from_root {
            Some((root, crossed)) if root == target => crossed,
            _ => Self::REFERENCE_OF_AN_ALIASED_TARGET,
        }
    }
}
