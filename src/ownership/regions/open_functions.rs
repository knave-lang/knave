use super::argument_lenders::Lenders;
use super::shrinking_types::ShrinkingTypes;
use crate::types::{MentionedGenerics, OpaqueTypes, Type, TypedBinder, TypedLambda, TypedProgram};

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

    pub(super) fn can_share_a_lifetime(&self, lambda: &TypedLambda, lenders: &Lenders) -> bool {
        lenders.is_empty()
            || (!self.result_emits_as_impl(lambda)
                && lambda
                    .params
                    .iter()
                    .filter(|param| lenders.contains(&param.binding))
                    .all(|param| ShrinkingTypes::new(self.program).include(&param.ty)))
    }

    fn result_emits_as_impl(&self, lambda: &TypedLambda) -> bool {
        (lambda.body.tail()).is_some_and(|tail| self.emits_as_impl(&tail.ty))
    }

    fn emits_as_impl(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        ty.holds_function() || OpaqueTypes::new(rust_types).occur_in(ty)
    }
}
