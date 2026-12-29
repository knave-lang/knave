use super::{
    ChildTyping, DeclaredFieldReads, FieldMoves, LiteralKinds, PastedTypes, PlainTypeDisplays,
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
    + PastedTypes
    + PlainTypeDisplays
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
        + PastedTypes
        + PlainTypeDisplays
        + UpdateBounds
{
}
