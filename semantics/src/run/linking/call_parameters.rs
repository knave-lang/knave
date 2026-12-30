use crate::types::{Borrow, Type, TypedArgument};

pub struct CallParameters;

impl CallParameters {
    pub fn of(function: &Type, arguments: &[TypedArgument]) -> Vec<Type> {
        let written = function.parameters().unwrap_or_default();
        (written.iter().zip(arguments))
            .map(|(written, argument)| Self::taken(written, argument))
            .collect()
    }

    fn taken(written: &Type, argument: &TypedArgument) -> Type {
        let is_changed = matches!(argument.borrow, Borrow::Mutable | Borrow::Reborrow);
        if is_changed && !matches!(written, Type::Mut(..)) {
            Type::mutable(written.clone())
        } else {
            written.clone()
        }
    }
}
