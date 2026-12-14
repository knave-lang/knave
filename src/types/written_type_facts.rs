use super::declarations::Declarations;
use super::trait_arguments::TraitArguments;
use super::type_arities::TypeArities;
use crate::core::BindingArena;

#[derive(Clone, Copy)]
pub(super) struct WrittenTypeFacts<'l> {
    pub(super) bindings: &'l BindingArena,
    pub(super) declarations: &'l Declarations,
    pub(super) trait_arguments: &'l TraitArguments,
    pub(super) type_arities: &'l TypeArities,
}
