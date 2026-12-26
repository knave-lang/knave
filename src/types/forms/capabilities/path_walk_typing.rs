use super::{
    CollectionLookups, FieldSteps, SliceShapes, StructBases, TypeFitting, UnknownResolution,
    Unknowns, VectorShapes,
};

pub(in crate::types) trait PathWalkTyping:
    CollectionLookups
    + FieldSteps
    + SliceShapes
    + StructBases
    + TypeFitting
    + UnknownResolution
    + Unknowns
    + VectorShapes
{
}

impl<C> PathWalkTyping for C where
    C: CollectionLookups
        + FieldSteps
        + SliceShapes
        + StructBases
        + TypeFitting
        + UnknownResolution
        + Unknowns
        + VectorShapes
{
}
