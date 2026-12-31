use crate::types::forms::{
    DeclaredFieldReads, FieldReadSources, LiteralKinds, PlainTypeDisplays, PrivateFields,
    ShallowResolution, StructDeclarations, TypeArguments, TypeFitting,
};

pub(in crate::types) trait FieldOwnerTyping:
    ShallowResolution
    + LiteralKinds
    + StructDeclarations
    + TypeArguments
    + TypeFitting
    + PlainTypeDisplays
    + PrivateFields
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
        + PrivateFields
        + FieldReadSources
        + DeclaredFieldReads
{
}
