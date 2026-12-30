#[derive(Clone, Copy, PartialEq, Eq)]
pub enum UseKind {
    Read,
    Received,
    Dropped,
}
