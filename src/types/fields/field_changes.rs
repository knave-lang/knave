use super::changed_field::ChangedField;
use super::field_reader::FieldReader;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) struct FieldChanges<'r> {
    reader: &'r FieldReader,
}

impl<'r> FieldChanges<'r> {
    pub(in crate::types) fn new(reader: &'r FieldReader) -> Self {
        Self { reader }
    }

    pub(in crate::types) fn within(&self, expr: &TypedExpr) -> bool {
        self.changes_here(expr) || expr.children().into_iter().any(|child| self.within(child))
    }

    fn changes_here(&self, expr: &TypedExpr) -> bool {
        let owner = Type::Generic(self.reader.owner);
        let changed = ChangedField::all_changed_by(expr);
        (changed.iter()).any(|field| *Unborrowed::of(&field.owner.ty) == owner)
    }
}
