use super::{KeyBorrows, MapKeys, PlaceWrites, UnknownResolution, Unknowns};

pub(in crate::types) trait MapWriteTyping:
    MapKeys + KeyBorrows + Unknowns + UnknownResolution + PlaceWrites
{
}

impl<C> MapWriteTyping for C where
    C: MapKeys + KeyBorrows + Unknowns + UnknownResolution + PlaceWrites
{
}
