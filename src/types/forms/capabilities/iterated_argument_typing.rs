use super::{
    BorrowedItemsExplanations, ChangedArguments, CollectionItemLookups, CopyOnlyUnknowns,
    CopyTypes, IteratorShapes, LiteralKinds, PipelineShapes, ShallowResolution, SyntheticCalls,
    TypeFitting,
};

pub(in crate::types) trait IteratedArgumentTyping:
    CollectionItemLookups
    + ShallowResolution
    + PipelineShapes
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
        + PipelineShapes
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
