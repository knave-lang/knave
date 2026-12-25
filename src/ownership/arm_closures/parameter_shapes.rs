use rustc_hash::FxHashSet;

use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::shape_bindings::ShapeBindings;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder, TypedProgram};

pub struct ParameterShapes<'p> {
    stored: &'p FxHashSet<BindingId>,
    borrowed: FxHashSet<BindingId>,
}

impl<'p> ParameterShapes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        let ownership = &program.ownership;
        Self {
            stored: &ownership.stored_function_parameters,
            borrowed: (ownership.borrowing_lambdas.values().flatten().copied()).collect(),
        }
    }

    pub fn of_definition(&self, parameter: &TypedBinder) -> ClosureShape<'p> {
        match parameter.ty {
            Type::Function(..) if self.keeps_the_passed_type(parameter) => {
                ClosureShape::Function(ClosureIdentity::Parameter(parameter.binding))
            }
            _ => ShapeBindings::shape_as_written(&parameter.ty),
        }
    }

    pub fn keeps_the_passed_type(&self, parameter: &TypedBinder) -> bool {
        !parameter.ty.is_reference() && !self.stored.contains(&parameter.binding)
    }

    pub fn of_closure(&self, parameter: &TypedBinder) -> ClosureShape<'p> {
        if self.borrowed.contains(&parameter.binding) {
            return ClosureShape::Function(ClosureIdentity::ClosureParameter(parameter.binding));
        }
        ShapeBindings::shape_as_written(&parameter.ty)
    }
}
