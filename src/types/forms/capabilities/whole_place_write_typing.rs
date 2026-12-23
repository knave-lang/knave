use super::{PlaceReads, PlaceWrites, TypeFitting, UnknownResolution, Unknowns};

pub(in crate::types) trait WholePlaceWriteTyping:
    Unknowns + PlaceReads + PlaceWrites + TypeFitting + UnknownResolution
{
}

impl<C> WholePlaceWriteTyping for C where
    C: Unknowns + PlaceReads + PlaceWrites + TypeFitting + UnknownResolution
{
}
