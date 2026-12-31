use crate::types::forms::{OpenWrites, PlaceWrites, Unknowns};

pub(in crate::types) trait OpenSetAtTyping:
    Unknowns + OpenWrites + PlaceWrites
{
}

impl<C> OpenSetAtTyping for C where C: Unknowns + OpenWrites + PlaceWrites {}
