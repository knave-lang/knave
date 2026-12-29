use super::dropped_value::DroppedValue;
use crate::source::Span;

#[derive(Clone, Copy)]
pub(super) enum ParameterOwner {
    Function,
    Closure,
    Loop,
    Template,
}

impl ParameterOwner {
    pub(super) fn dropped_parameter(self, span: Span) -> DroppedValue {
        match self {
            Self::Function => DroppedValue::FunctionParameter(span),
            Self::Closure | Self::Loop | Self::Template => DroppedValue::ClosureParameter(span),
        }
    }

    pub(super) fn keeps_body_locals_until_return(self) -> bool {
        match self {
            Self::Function | Self::Closure | Self::Template => true,
            Self::Loop => false,
        }
    }
}
