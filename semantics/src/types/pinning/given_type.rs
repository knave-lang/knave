use crate::core::BindingId;
use crate::types::ty::{GenericId, Type};
use crate::types::unborrowed::Unborrowed;

pub(in crate::types) enum GivenType {
    Struct(BindingId, Vec<Type>),
    CallerParameter(BindingId, GenericId),
    Other,
}

impl GivenType {
    pub(in crate::types) fn by_caller(caller: BindingId, given: &Type) -> Self {
        Self::by_caller_over(given, |_| Some(caller))
    }

    pub(super) fn by_caller_over(
        given: &Type,
        caller_over: impl Fn(GenericId) -> Option<BindingId>,
    ) -> Self {
        match Unborrowed::of(given) {
            Type::Named(owner, arguments) => Self::Struct(*owner, arguments.clone()),
            Type::Generic(parameter) => caller_over(*parameter).map_or(Self::Other, |caller| {
                Self::CallerParameter(caller, *parameter)
            }),
            _ => Self::Other,
        }
    }
}
