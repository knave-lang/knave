use super::wrapped_function::WrappedFunction;
use crate::core::{LambdaOrigin, NamedFunction};

#[derive(Clone, Debug)]
pub enum TypedLambdaOrigin {
    Written,
    WrapsFunction(WrappedFunction),
    NamesFunction(NamedFunction),
}

impl From<&LambdaOrigin> for TypedLambdaOrigin {
    fn from(origin: &LambdaOrigin) -> Self {
        match origin {
            LambdaOrigin::Written | LambdaOrigin::FieldKeyword(_) => Self::Written,
            LambdaOrigin::NamesFunction(function) => Self::NamesFunction(*function),
        }
    }
}

impl TypedLambdaOrigin {
    pub fn wrapped(&self) -> Option<&WrappedFunction> {
        match self {
            Self::WrapsFunction(wrapped) => Some(wrapped),
            Self::Written | Self::NamesFunction(_) => None,
        }
    }

    pub fn wrapped_mut(&mut self) -> Option<&mut WrappedFunction> {
        match self {
            Self::WrapsFunction(wrapped) => Some(wrapped),
            Self::Written | Self::NamesFunction(_) => None,
        }
    }

    pub fn named_function(&self) -> Option<NamedFunction> {
        match self {
            Self::NamesFunction(function) => Some(*function),
            Self::Written | Self::WrapsFunction(_) => None,
        }
    }
}
