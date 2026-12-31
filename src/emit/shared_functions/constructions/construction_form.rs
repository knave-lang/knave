#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum ConstructionForm {
    Array,
    Arguments,
    Fields,
    Inserts,
}
