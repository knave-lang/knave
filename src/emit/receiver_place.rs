use std::borrow::Cow;

use super::receiver_layers::ReceiverLayers;
use super::trait_call_writer::TraitCallWriter;
use crate::types::{
    LentPlaces, Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr, WrittenBorrows,
};

pub(super) struct ReceiverPlace<'e> {
    value: &'e TypedExpr,
    ty: Cow<'e, Type>,
    is_indexed: bool,
}

impl<'e> ReceiverPlace<'e> {
    pub(super) fn of(
        program: &'e TypedProgram,
        writer: &dyn TraitCallWriter,
        receiver: &'e TypedExpr,
    ) -> Self {
        let value = WrittenBorrows::beneath_every_layer(receiver);
        let is_indexed = writer.indexes_in_place(value);
        let ty = if is_indexed {
            Cow::Borrowed(Self::element_type(value))
        } else {
            Self::field_type(program, value).map_or(Cow::Borrowed(&value.ty), Cow::Owned)
        };
        Self {
            value,
            ty,
            is_indexed,
        }
    }

    fn element_type(value: &TypedExpr) -> &Type {
        match &value.ty {
            Type::Ref(_, element) => element,
            element => element,
        }
    }

    fn field_type(program: &TypedProgram, value: &TypedExpr) -> Option<Type> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) = &value.kind else {
            return None;
        };
        LentPlaces::new(program).declared_field(&owner.ty, &label.name)
    }

    pub(super) fn value(&self) -> &'e TypedExpr {
        self.value
    }

    pub(super) fn layers(&self) -> ReceiverLayers<'_> {
        ReceiverLayers::of(&self.ty)
    }

    pub(super) fn lets_rust_remove_its_layers(&self) -> bool {
        !self.is_indexed && self.layers().are_nested()
    }
}
