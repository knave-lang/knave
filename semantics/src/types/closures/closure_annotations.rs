use crate::types::rust_types::OpaqueTypes;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub struct ClosureAnnotations<'p> {
    program: &'p TypedProgram,
}

impl<'p> ClosureAnnotations<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn called_parameter_types<'l>(
        &self,
        callee: &TypedExpr,
        lambda: &'l TypedLambda,
    ) -> Vec<Option<&'l Type>> {
        if TypedLambda::inlinable_literal(callee).is_some() {
            self.nameable_parameter_types(lambda)
        } else {
            self.written_parameter_types(lambda)
        }
    }

    pub fn written_parameter_types<'l>(&self, lambda: &'l TypedLambda) -> Vec<Option<&'l Type>> {
        if self.are_left_out(lambda) {
            return vec![None; lambda.params.len()];
        }
        self.nameable_parameter_types(lambda)
    }

    fn nameable_parameter_types<'l>(&self, lambda: &'l TypedLambda) -> Vec<Option<&'l Type>> {
        let opaque = OpaqueTypes::new(self.program.declarations.types().rust_types());
        (lambda.params.iter())
            .map(|param| (!opaque.occur_in(&param.ty)).then_some(&param.ty))
            .collect()
    }

    pub fn are_left_out(&self, lambda: &TypedLambda) -> bool {
        self.leave_out((lambda.params.iter()).map(|param| &param.ty))
    }

    pub fn leave_out<'t>(&self, mut parameters: impl Iterator<Item = &'t Type>) -> bool {
        parameters.any(|parameter| self.is_boxed_object_reference(parameter))
    }

    fn is_boxed_object_reference(&self, ty: &Type) -> bool {
        let declared = self.program.declarations.types();
        matches!(ty, Type::Ref(_, inner) | Type::Mut(_, inner) if declared.boxed_object(inner).is_some())
    }
}
