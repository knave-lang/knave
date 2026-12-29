use super::dropped_value::DroppedValue;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) enum ParameterOwner {
    Function,
    Closure,
    Loop,
}

impl ParameterOwner {
    pub(super) fn dropped_parameter(self, span: Span) -> DroppedValue {
        match self {
            Self::Function => DroppedValue::FunctionParameter(span),
            Self::Closure | Self::Loop => DroppedValue::ClosureParameter(span),
        }
    }

    pub(super) fn keeps_body_locals_until_return(self) -> bool {
        match self {
            Self::Function | Self::Closure => true,
            Self::Loop => false,
        }
    }
}
