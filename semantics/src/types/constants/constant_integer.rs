use crate::core::WideInteger;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConstantInteger {
    Known(WideInteger),
    Unknown,
    Failed,
}
