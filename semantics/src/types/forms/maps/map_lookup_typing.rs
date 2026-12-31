use crate::types::forms::{KeyBorrows, MapKeys, OptionShapes, SyntheticCalls, Unknowns};

pub(in crate::types) trait MapLookupTyping:
    MapKeys + KeyBorrows + Unknowns + OptionShapes + SyntheticCalls
{
}

impl<C> MapLookupTyping for C where
    C: MapKeys + KeyBorrows + Unknowns + OptionShapes + SyntheticCalls
{
}
