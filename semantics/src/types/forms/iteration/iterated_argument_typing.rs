use crate::types::forms::{
    BorrowedItemsExplanations, ChangedArguments, CollectionItemLookups, CopyOnlyUnknowns,
    CopyTypes, IteratorItems, IteratorShapes, LiteralKinds, ShallowResolution, SyntheticCalls,
    TypeFitting,
};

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
