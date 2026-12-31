use super::changed_field::ChangedField;
use crate::types::fields::FieldReader;
use crate::types::typed::TypedExpr;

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
        let changed = ChangedField::all_changed_by(expr);
        (changed.iter()).any(|field| field.owner_parameter() == Some(self.reader.owner))
    }
}
