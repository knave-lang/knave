use crate::types::forms::{
    ArgumentTyping, CalleeFunctions, ChildTyping, CollectionAssumptions, PairParts,
    UnknownResolution,
};

pub(in crate::types) trait PairPartTyping:
    UnknownResolution
    + PairParts
    + CollectionAssumptions
    + ChildTyping
    + CalleeFunctions
    + ArgumentTyping
{
}

impl<C> PairPartTyping for C where
    C: UnknownResolution
        + PairParts
        + CollectionAssumptions
        + ChildTyping
        + CalleeFunctions
        + ArgumentTyping
{
}
