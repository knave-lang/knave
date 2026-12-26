use std::rc::Rc;

use crate::core::{BindingId, FieldLabel};
use crate::types::fields::FieldRead;
use crate::types::ty::Type;

pub(in crate::types) trait DeclaredFieldReads {
    fn declared_read(&self, owner: BindingId, field: &str, arguments: &[Type])
    -> Option<FieldRead>;
    fn closest_field_of(&self, owner: BindingId, label: &FieldLabel) -> Option<Rc<str>>;
    fn closest_declared_field(&self, label: &FieldLabel) -> Option<Rc<str>>;
}
