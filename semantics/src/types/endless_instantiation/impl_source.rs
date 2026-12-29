use crate::core::BindingArena;
use crate::types::typed_trait::TypedTrait;
use crate::types::typed_trait_impl::TypedTraitImpl;

#[derive(Clone, Copy)]
pub(super) struct ImplSource<'p> {
    pub(super) implementation: &'p TypedTraitImpl,
    pub(super) declaring: Option<&'p TypedTrait>,
    pub(super) bindings: &'p BindingArena,
}
