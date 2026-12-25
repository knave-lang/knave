use crate::core::BindingId;

#[derive(Clone, Copy)]
pub enum LiteralCapture {
    Nothing,
    Local(BindingId),
    Unsettled,
}

impl LiteralCapture {
    pub fn local(self) -> Option<BindingId> {
        match self {
            Self::Local(local) => Some(local),
            Self::Nothing | Self::Unsettled => None,
        }
    }
}
