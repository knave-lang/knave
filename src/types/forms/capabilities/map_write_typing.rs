use super::{KeyBorrows, MapKeys, PlaceWrites, Unknowns};

pub(in crate::types) trait MapWriteTyping:
    MapKeys + KeyBorrows + Unknowns + PlaceWrites
{
}

impl<C> MapWriteTyping for C where C: MapKeys + KeyBorrows + Unknowns + PlaceWrites {}
