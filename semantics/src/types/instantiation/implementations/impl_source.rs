use crate::core::BindingArena;
use crate::types::typed::{TypedTrait, TypedTraitImpl};

#[derive(Clone, Copy)]
pub(in crate::types::instantiation) struct ImplSource<'p> {
    pub(in crate::types::instantiation) implementation: &'p TypedTraitImpl,
    pub(in crate::types::instantiation) declaring: Option<&'p TypedTrait>,
    pub(in crate::types::instantiation) bindings: &'p BindingArena,
}
