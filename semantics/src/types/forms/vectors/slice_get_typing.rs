use crate::types::forms::{
    CollectionAssumptions, OptionShapes, SliceShapes, SyntheticCalls, Unknowns,
};

pub(in crate::types) trait SliceGetTyping:
    Unknowns + SliceShapes + OptionShapes + CollectionAssumptions + SyntheticCalls
{
}

impl<C> SliceGetTyping for C where
    C: Unknowns + SliceShapes + OptionShapes + CollectionAssumptions + SyntheticCalls
{
}
