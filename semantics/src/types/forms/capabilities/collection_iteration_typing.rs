use super::{
    CollectionItems, CollectionLookups, LiteralChecks, MapKeys, SliceIterationTyping, TypeDisplays,
    UnknownResolution,
};

pub(in crate::types) trait CollectionIterationTyping:
    SliceIterationTyping
    + UnknownResolution
    + LiteralChecks
    + CollectionLookups
    + CollectionItems
    + MapKeys
    + TypeDisplays
{
}

impl<C> CollectionIterationTyping for C where
    C: SliceIterationTyping
        + UnknownResolution
        + LiteralChecks
        + CollectionLookups
        + CollectionItems
        + MapKeys
        + TypeDisplays
{
}
