use crate::core::BindingArena;
use crate::types::typed_traits::TypedTrait;
use crate::types::typed_traits::TypedTraitImpl;

#[derive(Clone, Copy)]
pub(super) struct ImplSource<'p> {
    pub(super) implementation: &'p TypedTraitImpl,
    pub(super) declaring: Option<&'p TypedTrait>,
    pub(super) bindings: &'p BindingArena,
}
