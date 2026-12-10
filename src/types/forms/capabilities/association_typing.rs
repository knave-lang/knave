use super::{
    ChildTyping, CollectionLookups, FieldMoves, MapKeys, StructBases, TypeFitting,
    UnknownResolution, Unknowns, VectorShapes,
};

pub(in crate::types) trait AssociationTyping:
    ChildTyping
    + TypeFitting
    + Unknowns
    + UnknownResolution
    + CollectionLookups
    + VectorShapes
    + MapKeys
    + StructBases
    + FieldMoves
{
}

impl<C> AssociationTyping for C where
    C: ChildTyping
        + TypeFitting
        + Unknowns
        + UnknownResolution
        + CollectionLookups
        + VectorShapes
        + MapKeys
        + StructBases
        + FieldMoves
{
}
