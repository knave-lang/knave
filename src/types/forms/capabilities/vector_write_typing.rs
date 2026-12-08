use super::{PlaceWrites, SliceShapes, TypeFitting, Unknowns, VectorShapes};

pub(in crate::types) trait VectorWriteTyping:
    Unknowns + VectorShapes + SliceShapes + TypeFitting + PlaceWrites
{
}

impl<C> VectorWriteTyping for C where
    C: Unknowns + VectorShapes + SliceShapes + TypeFitting + PlaceWrites
{
}
