#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CollectionKind {
    Vector,
    Slice,
    SortedMap,
    HashMap,
}
