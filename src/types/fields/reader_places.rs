use super::field_reader::FieldReader;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};
use crate::types::unborrowed::Unborrowed;

pub(super) struct ReaderPlaces<'r> {
    reader: &'r FieldReader,
}

impl<'r> ReaderPlaces<'r> {
    pub(super) fn new(reader: &'r FieldReader) -> Self {
        Self { reader }
    }

    pub(super) fn reach(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(value, label)) => {
                let is_owner = Unborrowed::of(&value.ty) == &Type::Generic(self.reader.owner);
                is_owner && label.name == self.reader.field || self.reach(value)
            }
            _ => false,
        }
    }
}
