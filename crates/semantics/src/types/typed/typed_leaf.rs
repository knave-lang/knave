use crate::core::{BindingId, Literal};
use crate::types::macros::MacroCodeLeaf;
use crate::types::{ImplSelection, TemplateLeaf};

#[derive(Clone, Debug)]
pub enum TypedLeaf {
    Literal(Literal),
    Local(BindingId),
    Global(BindingId, Option<ImplSelection>),
    Rust(TemplateLeaf),
    MacroCode(MacroCodeLeaf),
}
