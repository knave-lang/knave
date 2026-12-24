use crate::core::BindingId;

pub(in crate::types) trait DeclaredNames {
    fn declared_name(&self, binding: BindingId) -> String;
}
