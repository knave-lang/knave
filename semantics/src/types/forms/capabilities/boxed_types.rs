use crate::core::BindingId;
use crate::types::ty::Type;

pub(in crate::types) trait BoxedTypes {
    fn is_box(&self, ty: &Type) -> bool;
    fn boxed_object(&self, ty: &Type) -> Option<BindingId>;
}
