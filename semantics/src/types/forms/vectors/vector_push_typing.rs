use crate::types::forms::{CollectionAssumptions, SyntheticCalls, Unknowns, VectorShapes};

pub(in crate::types) trait VectorPushTyping:
    Unknowns + VectorShapes + CollectionAssumptions + SyntheticCalls
{
}

impl<C> VectorPushTyping for C where
    C: Unknowns + VectorShapes + CollectionAssumptions + SyntheticCalls
{
}
