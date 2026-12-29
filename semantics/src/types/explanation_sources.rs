use super::declarations::Declarations;
use super::display::{NameDisplay, TypeDisplay};
use super::traits::DeriveRules;
use crate::core::BindingArena;

pub(super) struct ExplanationSources<'a> {
    pub(super) declarations: &'a Declarations,
    pub(super) bindings: &'a BindingArena,
    pub(super) display: TypeDisplay<'a>,
    pub(super) names: NameDisplay<'a>,
    pub(super) derive_rules: DeriveRules<'a>,
}
