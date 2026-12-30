use super::{Bindings, ChildTyping, FieldOwnerTyping, MacroFieldReads};

pub(in crate::types) trait FieldAccessTyping:
    FieldOwnerTyping + ChildTyping + Bindings + MacroFieldReads
{
}

impl<C> FieldAccessTyping for C where C: FieldOwnerTyping + ChildTyping + Bindings + MacroFieldReads {}
