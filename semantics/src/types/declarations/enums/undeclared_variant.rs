use std::rc::Rc;

use super::variant_shape::VariantShape;
use crate::core::{Expr, FieldLabel};
use crate::types::patterns::PatternFields;
use crate::types::ty::Type;
use crate::types::unification::Unifier;

pub(in crate::types) struct UndeclaredVariant {
    arity: usize,
}

impl UndeclaredVariant {
    pub(in crate::types) fn new(arity: usize) -> Self {
        Self { arity }
    }
}

impl VariantShape for UndeclaredVariant {
    fn storage(&self, _: &[Type], unifier: &mut Unifier) -> Vec<Type> {
        (0..self.arity).map(|_| unifier.fresh()).collect()
    }

    fn pattern_fields(&self) -> PatternFields<'_> {
        PatternFields::Positional(self.arity)
    }

    fn field_labels(&self, given: &[(FieldLabel, Expr)]) -> Option<Vec<Rc<str>>> {
        Some(given.iter().map(|(label, _)| label.name.clone()).collect())
    }

    fn is_result_ok(&self) -> bool {
        false
    }
}
