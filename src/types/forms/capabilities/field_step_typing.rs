use super::{Bindings, DeclaredFieldReads, StructUpdateTyping};

pub(in crate::types) trait FieldStepTyping:
    StructUpdateTyping + DeclaredFieldReads + Bindings
{
}

impl<C> FieldStepTyping for C where C: StructUpdateTyping + DeclaredFieldReads + Bindings {}
