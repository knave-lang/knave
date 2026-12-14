use rustc_hash::FxHashSet;

use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::type_path::TypePath;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedExprKind, TypedProgram};

#[derive(Default)]
pub struct FunctionPositions {
    wrapped: FxHashSet<Slot>,
}

impl FunctionPositions {
    pub fn of(program: &TypedProgram) -> Self {
        let parameters = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(lambda),
                _ => None,
            })
            .flat_map(|lambda| &lambda.params)
            .filter(|parameter| parameter.ty.holds_function());
        let mut positions = Self::default();
        for parameter in parameters {
            positions.add(parameter.binding, &parameter.ty);
        }
        positions
    }

    pub fn wraps(&self, slot: &Slot) -> bool {
        self.wrapped.contains(slot)
    }

    fn add(&mut self, parameter: BindingId, ty: &Type) {
        let mut walk = ParameterPositions {
            owner: SlotOwner::Parameter(parameter),
            wrapped: &mut self.wrapped,
        };
        walk.outside(ty, TypePath::default());
    }
}

struct ParameterPositions<'w> {
    owner: SlotOwner,
    wrapped: &'w mut FxHashSet<Slot>,
}

impl ParameterPositions<'_> {
    fn outside(&mut self, ty: &Type, path: TypePath) {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.outside(inner, path),
            Type::Named(_, arguments) => {
                for (part, argument) in arguments.iter().enumerate() {
                    self.outside(argument, path.child(part));
                }
            }
            Type::Function(_, parameters, result) => {
                self.parameters(parameters, &path);
                self.outside(result, path.result());
            }
            _ => {}
        }
    }

    fn inside(&mut self, ty: &Type, path: TypePath) {
        match ty {
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str) => {
                self.wrapped.insert(Slot::new(self.owner.clone(), path));
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.inside(inner, path),
            Type::Named(_, arguments) => {
                for (part, argument) in arguments.iter().enumerate() {
                    self.inside(argument, path.child(part));
                }
            }
            Type::Function(_, parameters, result) => {
                self.parameters(parameters, &path);
                self.inside(result, path.result());
            }
            _ => {}
        }
    }

    fn parameters(&mut self, parameters: &[Type], path: &TypePath) {
        for (part, parameter) in parameters.iter().enumerate() {
            self.inside(parameter, path.child(part));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FunctionPositions;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::ownership::text::slot::Slot;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::type_path::TypePath;
    use crate::types::Type;

    struct Positions;

    impl Positions {
        const PARAMETER: BindingId = BindingId::from_index(0);
        const WRAPPER: BindingId = BindingId::from_index(1);

        fn text() -> Type {
            Type::shared(Type::Primitive(PrimitiveType::String))
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn of(ty: Type) -> FunctionPositions {
            let mut positions = FunctionPositions::default();
            positions.add(Self::PARAMETER, &ty);
            positions
        }

        fn slot(owner: SlotOwner, path: Vec<usize>) -> Slot {
            Slot::new(owner, TypePath::from(path))
        }

        fn parameter(path: Vec<usize>) -> Slot {
            Self::slot(SlotOwner::Parameter(Self::PARAMETER), path)
        }
    }

    #[test]
    fn a_parameter_of_a_function_parameter_is_wrapped() {
        let positions = Positions::of(Positions::function(vec![Positions::text()], Type::unit()));
        assert!(positions.wraps(&Positions::parameter(vec![0])));
        assert!(!positions.wraps(&Positions::parameter(vec![1])));
        assert!(!positions.wraps(&Positions::parameter(Vec::new())));
    }

    #[test]
    fn a_function_reached_through_a_result_or_a_type_argument_is_wrapped() {
        let inner = Positions::function(vec![Positions::text()], Type::unit());
        let returned = Positions::of(Positions::function(Vec::new(), inner.clone()));
        let held = Positions::of(Type::shared(Type::Named(Positions::WRAPPER, vec![inner])));
        assert!(returned.wraps(&Positions::parameter(vec![TypePath::RESULT, 0])));
        assert!(held.wraps(&Positions::parameter(vec![0, 0])));
        assert!(!held.wraps(&Positions::parameter(vec![1, 0])));
    }

    #[test]
    fn text_anywhere_inside_a_function_parameter_is_wrapped() {
        let payload = Type::Named(Positions::WRAPPER, vec![Positions::text()]);
        let callback = Positions::function(vec![Positions::text()], Positions::text());
        let positions = Positions::of(Positions::function(
            vec![payload, Positions::function(vec![callback], Type::unit())],
            Type::unit(),
        ));
        assert!(positions.wraps(&Positions::parameter(vec![0, 0])));
        assert!(positions.wraps(&Positions::parameter(vec![1, 0, 0])));
        assert!(positions.wraps(&Positions::parameter(vec![1, 0, TypePath::RESULT])));
    }

    #[test]
    fn a_slot_that_is_no_function_parameter_is_not_wrapped() {
        let positions = Positions::of(Positions::text());
        let local = Positions::slot(SlotOwner::Local(Positions::PARAMETER), vec![0]);
        assert!(!positions.wraps(&Positions::parameter(vec![0])));
        assert!(!positions.wraps(&local));
    }
}
