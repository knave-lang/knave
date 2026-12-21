use super::{
    ChildTyping, FieldMoves, PlainTypeDisplays, ShallowResolution, StructConstructionTyping,
    TypeFitting, UpdateBounds,
};

pub(in crate::types) trait StructUpdateTyping:
    StructConstructionTyping
    + ChildTyping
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
        + FieldMoves
        + ShallowResolution
        + TypeFitting
        + PlainTypeDisplays
        + UpdateBounds
{
}
