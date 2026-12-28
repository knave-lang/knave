use crate::types::{Type, TypedProgram};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::emit) enum ResultBorrow {
    Nothing,
    Outside,
    OneParameter,
    SeveralParameters,
}

impl ResultBorrow {
    pub(in crate::emit) fn of(program: &TypedProgram, parameters: &[Type], result: &Type) -> Self {
        if !program.function_type_returns_borrow(result) {
            Self::Nothing
        } else if program.function_type_needs_outer_lifetime(parameters, result) {
            Self::Outside
        } else if program.function_type_needs_shared_lifetime(parameters, result) {
            Self::SeveralParameters
        } else {
            Self::OneParameter
        }
    }
}
