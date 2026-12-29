use crate::types::ty::Type;
use crate::types::typed::{TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub struct ClosureAnnotations<'p> {
    program: &'p TypedProgram,
}

impl<'p> ClosureAnnotations<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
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
