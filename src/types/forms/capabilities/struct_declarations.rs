use std::rc::Rc;

use crate::core::{BindingId, FieldLabel};
use crate::types::ty::Type;
use crate::types::written_parameters::{WrittenExtent, WrittenParts};

pub(in crate::types) trait StructDeclarations {
    fn instantiated_fields(&self, binding: BindingId, arguments: &[Type]) -> Vec<(Rc<str>, Type)>;
    fn written_fields(&self, binding: BindingId, arguments: WrittenExtent) -> WrittenParts;
    fn is_struct(&self, binding: BindingId) -> bool;
    fn names_struct(&self, ty: &Type) -> bool;
    fn structs_with_fields(&self, fields: &[&FieldLabel]) -> Vec<BindingId>;
}
