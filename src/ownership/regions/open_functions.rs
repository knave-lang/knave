use crate::types::{MentionedGenerics, Type, TypedBinder, TypedLambda, TypedProgram};

pub(super) struct OpenFunctions<'a> {
    program: &'a TypedProgram,
}

impl<'a> OpenFunctions<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn parameters<'l>(&self, lambda: &'l TypedLambda) -> Vec<&'l TypedBinder> {
        lambda
            .params
            .iter()
            .filter(|param| self.may_return_an_elided_borrow(&param.ty))
            .collect()
    }

    fn may_return_an_elided_borrow(&self, ty: &Type) -> bool {
        let Type::Function(_, parameters, result) = ty else {
            return false;
        };
        MentionedGenerics::of(result).exist()
            && !self.program.function_type_returns_borrow(result)
            && parameters
                .iter()
                .any(|parameter| self.program.borrow_lifetimes(parameter) > 0)
    }
}
