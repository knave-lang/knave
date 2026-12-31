use super::{CollectionAssumptions, OptionShapes, SliceShapes, Unknowns};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait SliceGetTyping:
    Unknowns + SliceShapes + OptionShapes + CollectionAssumptions + SyntheticCalls
{
}

impl<C> SliceGetTyping for C where
    C: Unknowns + SliceShapes + OptionShapes + CollectionAssumptions + SyntheticCalls
{
}
