use crate::core::PairPosition;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionAssumption {
    PushTarget,
    GetCollection,
    PairPartCollection(PairPosition),
}
