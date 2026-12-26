use std::rc::Rc;

use crate::core::BindingId;
use crate::types::inferred_at::InferredAt;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};
use crate::types::unborrowed::Unborrowed;

#[derive(Clone)]
pub(in crate::types) struct FieldReader {
    pub(in crate::types) binding: BindingId,
    pub(in crate::types) owner: GenericId,
    pub(in crate::types) read: Type,
    pub(in crate::types) field: Rc<str>,
    pub(in crate::types) trait_binding: BindingId,
    pub(in crate::types) inferred_at: InferredAt,
}

impl FieldReader {
    pub(in crate::types) fn reads_from_owner(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(value, label)) => {
                let is_owner = Unborrowed::of(&value.ty) == &Type::Generic(self.owner);
                is_owner && label.name == self.field || self.reads_from_owner(value)
            }
            _ => false,
        }
    }
}
