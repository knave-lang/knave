use super::{
    ChildTyping, DeclaredFieldReads, FieldMoves, LiteralKinds, PlainTypeDisplays, PrivateFields,
    StructConstructionTyping, TypeFitting, UnknownResolution, UpdateBounds,
};

pub(in crate::types) trait StructUpdateTyping:
    StructConstructionTyping
    + ChildTyping
    + DeclaredFieldReads
    + FieldMoves
    + LiteralKinds
    + TypeFitting
    + UnknownResolution
    + PlainTypeDisplays
    + PrivateFields
    + UpdateBounds
{
}

impl<C> StructUpdateTyping for C where
    C: StructConstructionTyping
        + ChildTyping
        + DeclaredFieldReads
        + FieldMoves
        + LiteralKinds
        + TypeFitting
        + UnknownResolution
        + PlainTypeDisplays
        + PrivateFields
        + UpdateBounds
{
}
