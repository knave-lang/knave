use super::definition_kind::DefinitionKind;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder};

#[derive(Clone, Copy)]
pub struct DefinedLocal<'w> {
    pub binding: BindingId,
    pub ty: &'w Type,
    pub kind: DefinitionKind,
}

impl<'w> From<&'w TypedBinder> for DefinedLocal<'w> {
    fn from(binder: &'w TypedBinder) -> Self {
        Self {
            binding: binder.binding,
            ty: &binder.ty,
            kind: DefinitionKind::Bound,
        }
    }
}
