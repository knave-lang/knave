#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum FailureKind {
    Refused,
    Waiting,
}
