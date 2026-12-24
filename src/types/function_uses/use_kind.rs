#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::types) enum UseKind {
    Call,
    Value,
}
