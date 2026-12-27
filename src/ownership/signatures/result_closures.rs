use crate::types::HiddenValues;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultClosures {
    Hidden(HiddenValues),
    HiddenOnceInstantiated,
    Pointers,
    FromArguments,
}

impl ResultClosures {
    pub fn hidden(self) -> Option<HiddenValues> {
        match self {
            Self::Hidden(hidden) => Some(hidden),
            Self::HiddenOnceInstantiated | Self::Pointers | Self::FromArguments => None,
        }
    }
}
