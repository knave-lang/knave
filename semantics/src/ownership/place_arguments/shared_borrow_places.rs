use crate::types::{
    LentPlaces, Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr,
};

pub(super) struct SharedBorrowPlaces<'p> {
    places: LentPlaces<'p>,
}

impl<'p> SharedBorrowPlaces<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            places: LentPlaces::new(program),
        }
    }

    pub(super) fn hold(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(_)) => Self::is_borrow_of_a_value(&place.ty),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                (self.places.declared_field(&owner.ty, &label.name))
                    .is_some_and(|declared| Self::is_borrow_of_a_value(&declared))
            }
            _ => false,
        }
    }

    pub(super) fn own(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                self.hold(owner) || self.own(owner)
            }
            _ => false,
        }
    }

    fn is_borrow_of_a_value(ty: &Type) -> bool {
        matches!(ty, Type::Ref(_, held) if !held.is_held_as_view())
    }
}
