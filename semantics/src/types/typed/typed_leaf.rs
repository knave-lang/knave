use std::rc::Rc;

use crate::core::{BindingId, Literal, RustTemplate};
use crate::types::ImplSelection;
use crate::types::macros::MacroCodeLeaf;

#[derive(Clone, Debug)]
pub enum TypedLeaf {
    Literal(Literal),
    Local(BindingId),
    Global(BindingId, Option<ImplSelection>),
    Rust(Rc<RustTemplate>),
    MacroCode(MacroCodeLeaf),
}
