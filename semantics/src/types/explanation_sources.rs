use super::declarations::Declarations;
use super::traits::DeriveRules;
use super::ty::{NameDisplay, TypeDisplay};
use crate::core::BindingArena;

pub(super) struct ExplanationSources<'a> {
    pub(super) declarations: &'a Declarations,
    pub(super) bindings: &'a BindingArena,
    pub(super) display: TypeDisplay<'a>,
    pub(super) names: NameDisplay<'a>,
    pub(super) derive_rules: DeriveRules<'a>,
}
