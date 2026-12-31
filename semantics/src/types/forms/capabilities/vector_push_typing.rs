use super::{CollectionAssumptions, Unknowns, VectorShapes};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait VectorPushTyping:
    Unknowns + VectorShapes + CollectionAssumptions + SyntheticCalls
{
}

impl<C> VectorPushTyping for C where
    C: Unknowns + VectorShapes + CollectionAssumptions + SyntheticCalls
{
}
