use std::borrow::Cow;

use crate::types::{LentPlaces, Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub(super) struct ReceiverPlace<'e> {
    program: &'e TypedProgram,
    value: &'e TypedExpr,
}

impl<'e> ReceiverPlace<'e> {
    pub(super) fn of(program: &'e TypedProgram, receiver: &'e TypedExpr) -> Self {
        Self {
            program,
            value: Self::beneath_written_borrows(receiver),
        }
    }

    fn beneath_written_borrows(value: &TypedExpr) -> &TypedExpr {
        match &value.kind {
            TypedExprKind::Borrow(_, place) | TypedExprKind::Deref(place) => {
                Self::beneath_written_borrows(place)
            }
            _ => value,
        }
    }

    pub(super) fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub(super) fn element_type(&self) -> &'e Type {
        match &self.value.ty {
            Type::Ref(_, element) => element,
            element => element,
        }
    }

    pub(super) fn ty(&self) -> Cow<'e, Type> {
        (self.field_type()).map_or(Cow::Borrowed(&self.value.ty), Cow::Owned)
    }

    fn field_type(&self) -> Option<Type> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &self.value.kind else {
            return None;
        };
        LentPlaces::new(self.program).declared_field(&owner.ty, &label.name)
    }
}
