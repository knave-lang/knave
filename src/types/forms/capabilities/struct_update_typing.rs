use super::{
    ChildTyping, DeclaredFieldReads, FieldMoves, LiteralKinds, PlainTypeDisplays,
    ShallowResolution, StructConstructionTyping, TypeFitting, UpdateBounds,
};

pub(in crate::types) trait StructUpdateTyping:
    StructConstructionTyping
    + ChildTyping
    + DeclaredFieldReads
    + FieldMoves
    + LiteralKinds
    + ShallowResolution
    + TypeFitting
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
        + ShallowResolution
        + TypeFitting
        + PlainTypeDisplays
        + UpdateBounds
{
}
