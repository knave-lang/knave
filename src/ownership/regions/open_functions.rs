use super::argument_lenders::Lenders;
use super::shrinking_types::ShrinkingTypes;
use crate::types::{Type, TypedBinder, TypedLambda, TypedProgram};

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
        Self::mentions_a_generic(result)
            && !self.program.function_type_returns_borrow(result)
            && parameters
                .iter()
                .any(|parameter| self.program.borrow_lifetimes(parameter) > 0)
    }

    fn mentions_a_generic(ty: &Type) -> bool {
        matches!(ty, Type::Generic(_)) || ty.parts().into_iter().any(Self::mentions_a_generic)
    }

    pub(super) fn can_share_a_lifetime(&self, lambda: &TypedLambda, lenders: &Lenders) -> bool {
        lenders.is_empty()
            || (!self.returns_an_opaque_type(lambda)
                && lambda
                    .params
                    .iter()
                    .filter(|param| lenders.contains(&param.binding))
                    .all(|param| ShrinkingTypes::new(self.program).include(&param.ty)))
    }

    fn returns_an_opaque_type(&self, lambda: &TypedLambda) -> bool {
        (lambda.body.tail()).is_some_and(|tail| self.holds_an_opaque_type(&tail.ty))
    }

    fn holds_an_opaque_type(&self, ty: &Type) -> bool {
        let rust_types = self.program.declarations.types().rust_types();
        match ty {
            Type::Function(..) => true,
            Type::Named(binding, _) if rust_types.is_opaque(*binding) => true,
            _ => (ty.parts().into_iter()).any(|part| self.holds_an_opaque_type(part)),
        }
    }
}
