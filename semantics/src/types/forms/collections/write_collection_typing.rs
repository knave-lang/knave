use crate::types::forms::{
    CollectionLookups, OpenUnknowns, PlainTypeDisplays, ReferentCollections, TypeUnification,
    UnknownResolution, Unknowns, VectorShapes,
};

pub(in crate::types) trait WriteCollectionTyping:
    Unknowns
    + UnknownResolution
    + OpenUnknowns
    + TypeUnification
    + CollectionLookups
    + ReferentCollections
    + VectorShapes
    + PlainTypeDisplays
{
}

impl<C> WriteCollectionTyping for C where
    C: Unknowns
        + UnknownResolution
        + OpenUnknowns
        + TypeUnification
        + CollectionLookups
        + ReferentCollections
        + VectorShapes
        + PlainTypeDisplays
{
}
