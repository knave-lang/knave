use super::{CollectionLookups, PairShapes, UnknownResolution};

pub(in crate::types) trait CollectionItemLookups:
    UnknownResolution + CollectionLookups + PairShapes
{
}

impl<C> CollectionItemLookups for C where C: UnknownResolution + CollectionLookups + PairShapes {}
