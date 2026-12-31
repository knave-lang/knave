use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct FoundMove {
    pub diagnostic: Diagnostic,
    pub is_decided: bool,
    pub moved_parameter: Option<MovedParameter>,
}

#[derive(Clone, Copy)]
pub enum MovedParameter {
    Used(BindingId),
    TakenBy(BindingId),
}

impl MovedParameter {
    pub fn binding(self) -> BindingId {
        match self {
            Self::Used(parameter) | Self::TakenBy(parameter) => parameter,
        }
    }
}
