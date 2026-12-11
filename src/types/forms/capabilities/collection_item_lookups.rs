use super::{CollectionLookups, PairShapes, SliceTypes, UnknownResolution};

pub(in crate::types) trait CollectionItemLookups:
    UnknownResolution + SliceTypes + CollectionLookups + PairShapes
{
}

impl<C> CollectionItemLookups for C where
    C: UnknownResolution + SliceTypes + CollectionLookups + PairShapes
{
}
