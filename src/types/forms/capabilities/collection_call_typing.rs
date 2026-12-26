use super::{
    AssociationTyping, ChildTyping, CollectionIterationTyping, MapIterationTyping, MapKeyTraits,
    MapLookupTyping, MapWriteTyping, MissingTraitReports, OpenSetAtSelection, OpenSetAtTyping,
    PairPartTyping, PlainTypeDisplays, SliceGetTyping, StringPushTyping, TraitSatisfaction,
    VectorPushTyping, VectorWriteTyping, WholePlaceWriteTyping, WriteCollectionTyping,
};

pub(in crate::types) trait CollectionCallTyping:
    ChildTyping
    + AssociationTyping
    + CollectionIterationTyping
    + MapIterationTyping
    + MapLookupTyping
    + MapWriteTyping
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
    + VectorWriteTyping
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
        + MapWriteTyping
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
        + VectorWriteTyping
        + WholePlaceWriteTyping
        + WriteCollectionTyping
{
}
