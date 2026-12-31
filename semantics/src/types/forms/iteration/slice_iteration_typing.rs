use crate::types::forms::{IteratorShapes, SliceShapes, SyntheticCalls, Unknowns};

pub(in crate::types) trait SliceIterationTyping:
    Unknowns + SliceShapes + IteratorShapes + SyntheticCalls
{
}

impl<C> SliceIterationTyping for C where C: Unknowns + SliceShapes + IteratorShapes + SyntheticCalls {}
