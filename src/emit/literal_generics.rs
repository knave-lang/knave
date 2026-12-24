use rustc_hash::FxHashSet;

use crate::types::number_literals::WrittenNumber;
use crate::types::{GenericId, Type, TypedExpr};

#[derive(Default)]
pub struct LiteralGenerics {
    generics: FxHashSet<GenericId>,
}

impl LiteralGenerics {
    pub fn of(value: &TypedExpr) -> FxHashSet<GenericId> {
        let mut found = Self::default();
        found.expr(value);
        found.generics
    }

    fn expr(&mut self, expr: &TypedExpr) {
        for written in WrittenNumber::all_directly_in(expr) {
            self.note(written.ty);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn note(&mut self, literal_type: &Type) {
        if let Type::Generic(generic) = literal_type {
            self.generics.insert(*generic);
        }
    }
}
