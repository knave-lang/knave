use std::rc::Rc;

use crate::core::{BindingId, Expr, FieldLabel};
use crate::types::ty::Type;

pub(in crate::types) trait StructDeclarations {
    fn instantiated_fields(&self, binding: BindingId, arguments: &[Type]) -> Vec<(Rc<str>, Type)>;
    fn is_struct(&self, binding: BindingId) -> bool;
    fn names_struct(&self, ty: &Type) -> bool;
    fn structs_with_fields(&self, fields: &[(FieldLabel, Expr)]) -> Vec<BindingId>;
}
