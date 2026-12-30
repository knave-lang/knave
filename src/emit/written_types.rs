use super::place::Place;
use crate::types::{ClosureAnnotations, OpaqueTypes, Type, TypedExpr, TypedLambda, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct WrittenTypes<'a> {
    program: &'a TypedProgram,
}

impl<'a> WrittenTypes<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn of_called_literal(
        &self,
        callee: &TypedExpr,
        closure: &TypedLambda,
    ) -> Vec<Place> {
        let annotations = ClosureAnnotations::new(self.program);
        Self::of_parameters(annotations.called_parameter_types(callee, closure))
    }

    pub(super) fn of_closure_parameters(&self, closure: &TypedLambda) -> Vec<Place> {
        let annotations = ClosureAnnotations::new(self.program);
        Self::of_parameters(annotations.written_parameter_types(closure))
    }

    fn of_parameters(written: Vec<Option<&Type>>) -> Vec<Place> {
        (written.into_iter())
            .map(|written| written.map_or(Place::Open, |_| Place::Stated))
            .collect()
    }

    pub(super) fn of_declared_parameters(&self, function: &TypedLambda) -> Vec<Place> {
        (function.params.iter())
            .map(|param| self.of_type(&param.ty))
            .collect()
    }

    pub(super) fn of_type(&self, ty: &Type) -> Place {
        let opaque = OpaqueTypes::new(self.program.declarations.types().rust_types());
        if opaque.occur_in(ty) {
            Place::Open
        } else {
            Place::Stated
        }
    }
}
