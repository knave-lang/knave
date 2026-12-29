use super::{
    AssociationTyping, ChildTyping, CollectionIterationTyping, MapIterationTyping, MapKeyTraits,
    MapLookupTyping, MissingTraitReports, OpenSetAtSelection, OpenSetAtTyping, PairPartTyping,
    PathWriteTyping, PlainTypeDisplays, SliceGetTyping, StringPushTyping, TraitSatisfaction,
    VectorPushTyping, WholePlaceWriteTyping, WriteCollectionTyping,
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
