use crate::core::{BindingId, BindingKind};
use crate::types::problems::OwnerName;

pub(in crate::types) trait Bindings {
    fn binding_name(&self, binding: BindingId) -> String;
    fn shown_name(&self, binding: BindingId) -> String;
    fn owner_name(&self, binding: BindingId) -> OwnerName;
    fn binding_kind(&self, binding: BindingId) -> BindingKind;
}
