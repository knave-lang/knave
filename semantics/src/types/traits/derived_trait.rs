#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum DerivedTrait {
    Written(&'static str),
    Structural,
}
