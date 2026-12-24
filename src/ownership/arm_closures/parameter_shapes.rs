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
            Type::Function(..) if !self.stored.contains(&parameter.binding) => {
                ClosureShape::Function(ClosureIdentity::Parameter(parameter.binding))
            }
            _ => Self::as_written(&parameter.ty),
        }
    }

    pub fn of_closure(&self, parameter: &TypedBinder) -> ClosureShape<'p> {
        if self.borrowed.contains(&parameter.binding) {
            return ClosureShape::Function(ClosureIdentity::ClosureParameter(parameter.binding));
        }
        Self::as_written(&parameter.ty)
    }

    fn as_written(ty: &Type) -> ClosureShape<'p> {
        let function = if ty.is_reference() {
            ClosureIdentity::BorrowedFunction
        } else {
            ClosureIdentity::PlainFunction
        };
        ShapeBindings::new(ClosureShape::Function(function)).instantiate(ty.referent())
    }
}
