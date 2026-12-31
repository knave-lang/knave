use std::rc::Rc;

use crate::core::{Expr, FieldLabel};
use crate::types::patterns::PatternFields;
use crate::types::ty::Type;
use crate::types::unification::Unifier;

pub(in crate::types) trait VariantShape {
    fn storage(&self, arguments: &[Type], unifier: &mut Unifier) -> Vec<Type>;

    fn pattern_fields(&self) -> PatternFields<'_>;

    fn field_labels(&self, given: &[(FieldLabel, Expr)]) -> Option<Vec<Rc<str>>>;

    fn is_result_ok(&self) -> bool;
}
