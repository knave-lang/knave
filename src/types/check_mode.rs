use super::open_literals::{OpenScheme, OpenSchemes};
use crate::core::BindingId;

#[derive(Clone, Default)]
pub enum CheckMode {
    #[default]
    Program,
    OpenCalls(OpenSchemes),
    WithoutRefusedCalls,
}

impl CheckMode {
    pub fn is_trial(&self) -> bool {
        !matches!(self, Self::Program)
    }

    pub(super) fn open_scheme_of(&self, function: BindingId) -> Option<&OpenScheme> {
        match self {
            Self::OpenCalls(schemes) => schemes.of(function),
            Self::Program | Self::WithoutRefusedCalls => None,
        }
    }
}
