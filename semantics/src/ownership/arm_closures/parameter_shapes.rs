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
            borrowed: (ownership.lambdas.borrowing.values().flatten().copied()).collect(),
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

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::ParameterShapes;
    use crate::core::BindingId;
    use crate::source::{SourceId, Span};
    use crate::types::{ClosureKind, Type, TypedBinder};

    struct Parameters {
        stored: FxHashSet<BindingId>,
    }

    impl Parameters {
        fn keep_the_type_passed_to(&self, ty: Type) -> bool {
            let shapes = ParameterShapes {
                stored: &self.stored,
                borrowed: FxHashSet::default(),
            };
            shapes.keeps_the_passed_type(&TypedBinder {
                binding: Self::binding(),
                ty,
                span: Span::new(SourceId::new(0), 0..0),
                annotated: true,
                names_its_type: true,
                written_view: false,
                bound_by: None,
            })
        }

        fn binding() -> BindingId {
            BindingId::from_index(0)
        }

        fn function() -> Type {
            Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::bool()))
        }
    }

    #[test]
    fn a_parameter_that_borrows_a_function_takes_a_function_pointer() {
        let parameters = Parameters {
            stored: FxHashSet::default(),
        };
        assert!(parameters.keep_the_type_passed_to(Parameters::function()));
        assert!(!parameters.keep_the_type_passed_to(Type::shared(Parameters::function())));
    }

    #[test]
    fn a_stored_parameter_takes_a_function_pointer() {
        let parameters = Parameters {
            stored: FxHashSet::from_iter([Parameters::binding()]),
        };
        assert!(!parameters.keep_the_type_passed_to(Parameters::function()));
    }
}
