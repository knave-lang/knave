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
        let mut params = lambda.params.iter();
        params.any(|param| self.is_boxed_object_reference(&param.ty))
    }

    fn is_boxed_object_reference(&self, ty: &Type) -> bool {
        let declared = self.program.declarations.types();
        matches!(ty, Type::Ref(_, inner) | Type::Mut(_, inner) if declared.boxed_object(inner).is_some())
    }
}
