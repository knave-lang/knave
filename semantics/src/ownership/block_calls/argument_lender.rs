#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ArgumentLender {
    Caller,
    Argument,
    Unknown,
}
