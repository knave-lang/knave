use super::{
    ChildTyping, DeclaredFieldReads, FieldMoves, PlainTypeDisplays, ShallowResolution,
    StructConstructionTyping, TypeFitting, UpdateBounds,
};

pub(in crate::types) trait StructUpdateTyping:
    StructConstructionTyping
    + ChildTyping
    + DeclaredFieldReads
    + FieldMoves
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
        + ShallowResolution
        + TypeFitting
        + PlainTypeDisplays
        + UpdateBounds
{
}
