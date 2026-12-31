use crate::core::BindingArena;
use crate::types::declarations::Declarations;
use crate::types::traits::DeriveRules;
use crate::types::ty::{NameDisplay, TypeDisplay};

pub(in crate::types) struct ExplanationSources<'a> {
    pub(in crate::types) declarations: &'a Declarations,
    pub(in crate::types) bindings: &'a BindingArena,
    pub(in crate::types) display: TypeDisplay<'a>,
    pub(in crate::types) names: NameDisplay<'a>,
    pub(in crate::types) derive_rules: DeriveRules<'a>,
}
