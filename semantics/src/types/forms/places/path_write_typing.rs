use crate::types::forms::{KeyBorrows, MapKeys, PathWalks, PlaceWrites, SliceShapes, Unknowns};

pub(in crate::types) trait PathWriteTyping:
    KeyBorrows + MapKeys + PathWalks + PlaceWrites + SliceShapes + Unknowns
{
}

impl<C> PathWriteTyping for C where
    C: KeyBorrows + MapKeys + PathWalks + PlaceWrites + SliceShapes + Unknowns
{
}
