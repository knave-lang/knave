use super::{PairPartTyping, StringPushTyping, WriteCollectionTyping};
use crate::types::forms::{
    AssociationTyping, ChildTyping, CollectionIterationTyping, MapIterationTyping, MapKeyTraits,
    MapLookupTyping, MissingTraitReports, OpenSetAtSelection, OpenSetAtTyping, PathWriteTyping,
    PlainTypeDisplays, SliceGetTyping, TraitSatisfaction, VectorPushTyping, WholePlaceWriteTyping,
};

pub(in crate::types) trait CollectionCallTyping:
    ChildTyping
    + AssociationTyping
    + CollectionIterationTyping
    + MapIterationTyping
    + MapLookupTyping
    + MapKeyTraits
    + MissingTraitReports
    + OpenSetAtSelection
    + OpenSetAtTyping
    + PairPartTyping
    + PlainTypeDisplays
    + SliceGetTyping
    + StringPushTyping
    + TraitSatisfaction
    + VectorPushTyping
    + PathWriteTyping
    + WholePlaceWriteTyping
    + WriteCollectionTyping
{
}

impl<C> CollectionCallTyping for C where
    C: ChildTyping
        + AssociationTyping
        + CollectionIterationTyping
        + MapIterationTyping
        + MapLookupTyping
        + MapKeyTraits
        + MissingTraitReports
        + OpenSetAtSelection
        + OpenSetAtTyping
        + PairPartTyping
        + PlainTypeDisplays
        + SliceGetTyping
        + StringPushTyping
        + TraitSatisfaction
        + VectorPushTyping
        + PathWriteTyping
        + WholePlaceWriteTyping
        + WriteCollectionTyping
{
}
