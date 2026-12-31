use super::{IteratorShapes, SliceShapes, Unknowns};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait SliceIterationTyping:
    Unknowns + SliceShapes + IteratorShapes + SyntheticCalls
{
}

impl<C> SliceIterationTyping for C where C: Unknowns + SliceShapes + IteratorShapes + SyntheticCalls {}
