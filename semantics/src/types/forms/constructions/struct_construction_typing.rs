use crate::types::forms::{Bindings, ExpectedChildTyping, StructDeclarations, TypeArguments};

pub(in crate::types) trait StructConstructionTyping:
    Bindings + TypeArguments + StructDeclarations + ExpectedChildTyping
{
}

impl<C> StructConstructionTyping for C where
    C: Bindings + TypeArguments + StructDeclarations + ExpectedChildTyping
{
}
