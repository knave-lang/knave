use super::{
    BorrowedItemsExplanations, ChangedArguments, CollectionItemLookups, CopyOnlyUnknowns,
    CopyTypes, IteratorItems, IteratorShapes, LiteralKinds, ShallowResolution, TypeFitting,
};
use crate::types::forms::SyntheticCalls;

pub(in crate::types) trait IteratedArgumentTyping:
    CollectionItemLookups
    + ShallowResolution
    + IteratorItems
    + IteratorShapes
    + CopyTypes
    + CopyOnlyUnknowns
    + LiteralKinds
    + SyntheticCalls
    + TypeFitting
    + BorrowedItemsExplanations
    + ChangedArguments
{
}

impl<C> IteratedArgumentTyping for C where
    C: CollectionItemLookups
        + ShallowResolution
        + IteratorItems
        + IteratorShapes
        + CopyTypes
        + CopyOnlyUnknowns
        + LiteralKinds
        + SyntheticCalls
        + TypeFitting
        + BorrowedItemsExplanations
        + ChangedArguments
{
}
