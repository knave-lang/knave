use super::ImplPosition;
use crate::core::BindingId;
use crate::types::ty::GenericId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImplSelection {
    Written(ImplPosition),
    RustImpl,
    TypeParameter(GenericId),
    TraitObject(BindingId),
    NotFound,
}
