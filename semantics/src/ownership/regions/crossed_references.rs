use super::store::Store;
use crate::core::BindingId;
use crate::types::{AccessStep, Type, TypedAssignment, TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct CrossedReferences {
    count: usize,
}

impl CrossedReferences {
    pub(super) fn by_assignment(assignment: &TypedAssignment) -> Self {
        let mut reached = &assignment.place().value.ty;
        let mut count = 0;
        for step in assignment.path.steps() {
            count += Self::leading(reached);
            match (step, Self::beneath_references(reached).parts().next()) {
                (AccessStep::Index(_), Some(element)) => reached = element,
                _ => return Self { count },
            }
        }
        let replaced = Self::leading(Self::item_type(assignment));
        Self {
            count: count + Self::leading(reached).saturating_sub(replaced),
        }
    }

    fn item_type(assignment: &TypedAssignment) -> &Type {
        let mut taken = assignment.template.ty.parts();
        (taken.nth(assignment.value_position()))
            .expect("an assignment template takes the assigned value")
    }

    pub(super) fn by_call(store: &Store, argument: &Type) -> Self {
        let through_argument = store.crossed_references + Self::leading(argument);
        Self {
            count: through_argument.saturating_sub(store.leading_references),
        }
    }

    pub(super) fn counted_from_root(self, target: &TypedExpr) -> Option<(BindingId, usize)> {
        match &target.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(root)) => Some((*root, self.count)),
            TypedExprKind::Borrow(_, place) => Self {
                count: self.count.saturating_sub(1),
            }
            .counted_from_root(place),
            _ => (target.field_place()).map(|place| (place.root, Self::leading(place.root_type))),
        }
    }

    pub(super) fn leading(ty: &Type) -> usize {
        if ty.is_reference() {
            1 + Self::leading(ty.referent())
        } else {
            0
        }
    }

    fn beneath_references(ty: &Type) -> &Type {
        if ty.is_reference() {
            Self::beneath_references(ty.referent())
        } else {
            ty
        }
    }
}
