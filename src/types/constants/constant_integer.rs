#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstantInteger {
    Known(i128),
    Unknown,
    Failed,
}
