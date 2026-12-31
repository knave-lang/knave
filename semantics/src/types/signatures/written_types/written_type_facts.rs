use super::trait_arguments::TraitArguments;
use crate::core::BindingArena;
use crate::types::declarations::{Declarations, TypeArities};

#[derive(Clone, Copy)]
pub(in crate::types) struct WrittenTypeFacts<'l> {
    pub(in crate::types) bindings: &'l BindingArena,
    pub(in crate::types) declarations: &'l Declarations,
    pub(in crate::types) trait_arguments: &'l TraitArguments,
    pub(in crate::types) type_arities: &'l TypeArities,
}
