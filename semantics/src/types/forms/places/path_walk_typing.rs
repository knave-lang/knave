use crate::types::forms::{
    CollectionLookups, FieldSteps, ReferentCollections, SliceShapes, StructBases, TypeDisplays,
    TypeFitting, UnknownResolution, Unknowns, VectorShapes,
};

pub(in crate::types) trait PathWalkTyping:
    CollectionLookups
    + FieldSteps
    + ReferentCollections
    + SliceShapes
    + StructBases
    + TypeDisplays
    + TypeFitting
    + UnknownResolution
    + Unknowns
    + VectorShapes
{
}

impl<C> PathWalkTyping for C where
    C: CollectionLookups
        + FieldSteps
        + ReferentCollections
        + SliceShapes
        + StructBases
        + TypeDisplays
        + TypeFitting
        + UnknownResolution
        + Unknowns
        + VectorShapes
{
}
