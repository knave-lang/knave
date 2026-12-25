use crate::core::BindingId;

#[derive(Clone, Copy)]
pub enum LiteralCapture {
    Nothing,
    Local(BindingId),
    Unsettled,
}
