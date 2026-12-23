use super::{
    DeclaredFieldReads, FieldReadSources, LiteralKinds, PlainTypeDisplays, ShallowResolution,
    StructDeclarations, TypeArguments, TypeFitting,
};

pub(in crate::types) trait FieldOwnerTyping:
    ShallowResolution
    + LiteralKinds
    + StructDeclarations
    + TypeArguments
    + TypeFitting
    + PlainTypeDisplays
    + FieldReadSources
    + DeclaredFieldReads
{
}

impl<C> FieldOwnerTyping for C where
    C: ShallowResolution
        + LiteralKinds
        + StructDeclarations
        + TypeArguments
        + TypeFitting
        + PlainTypeDisplays
        + FieldReadSources
        + DeclaredFieldReads
{
}
