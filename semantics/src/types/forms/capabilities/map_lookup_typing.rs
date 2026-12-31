use super::{KeyBorrows, MapKeys, OptionShapes, Unknowns};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait MapLookupTyping:
    MapKeys + KeyBorrows + Unknowns + OptionShapes + SyntheticCalls
{
}

impl<C> MapLookupTyping for C where
    C: MapKeys + KeyBorrows + Unknowns + OptionShapes + SyntheticCalls
{
}
