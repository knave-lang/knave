use super::FieldOwnerTyping;
use crate::types::forms::{Bindings, ChildTyping, MacroFieldReads};

pub(in crate::types) trait FieldAccessTyping:
    FieldOwnerTyping + ChildTyping + Bindings + MacroFieldReads
{
}

impl<C> FieldAccessTyping for C where C: FieldOwnerTyping + ChildTyping + Bindings + MacroFieldReads {}
