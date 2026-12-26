use super::{
    ChildTyping, FieldMoves, PlainTypeDisplays, PrivateFields, ShallowResolution,
    StructConstructionTyping, TypeFitting, UpdateBounds,
};

pub(in crate::types) trait StructUpdateTyping:
    StructConstructionTyping
    + ChildTyping
    + FieldMoves
    + ShallowResolution
    + TypeFitting
    + PlainTypeDisplays
    + PrivateFields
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
        + PrivateFields
        + UpdateBounds
{
}
