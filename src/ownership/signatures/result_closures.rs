use crate::types::HiddenValues;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultClosures {
    Hidden(HiddenValues),
    Pointers,
    FromArguments,
}

impl ResultClosures {
    pub fn hidden(self) -> Option<HiddenValues> {
        match self {
            Self::Hidden(hidden) => Some(hidden),
            Self::Pointers | Self::FromArguments => None,
        }
    }
}
