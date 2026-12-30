#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum ApplicationForm {
    Array,
    Fields,
    Call,
    Method,
    Block,
    WrittenTemplate,
}
