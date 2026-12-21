use rustc_hash::FxHashSet;

use super::slot::Slot;
use super::slot_owner::SlotOwner;
use super::type_path::TypePath;
use crate::core::{BindingId, PrimitiveType};
use crate::types::{Type, TypedExprKind, TypedProgram};

#[derive(Default)]
pub struct WrappedTextSlots {
    wrapped: FxHashSet<Slot>,
}

impl WrappedTextSlots {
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
        let mut walk = ParameterSlotWalk {
            owner: SlotOwner::Parameter(parameter),
            wrapped: &mut self.wrapped,
        };
        walk.outside_parameters(ty, TypePath::default());
    }
}

struct ParameterSlotWalk<'w> {
    owner: SlotOwner,
    wrapped: &'w mut FxHashSet<Slot>,
}

impl ParameterSlotWalk<'_> {
    fn outside_parameters(&mut self, ty: &Type, path: TypePath) {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.outside_parameters(inner, path),
            Type::Named(_, arguments) => {
                for (part, argument) in arguments.iter().enumerate() {
                    self.outside_parameters(argument, path.child(part));
                }
            }
            Type::Function(_, parameters, result) => {
                self.parameters(parameters, &path);
                self.outside_parameters(result, path.result());
            }
            _ => {}
        }
    }

    fn inside_parameter(&mut self, ty: &Type, path: TypePath) {
        match ty {
            Type::Primitive(PrimitiveType::String | PrimitiveType::Str) => {
                self.wrapped.insert(Slot::new(self.owner.clone(), path));
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.inside_parameter(inner, path),
            Type::Named(_, arguments) => {
                for (part, argument) in arguments.iter().enumerate() {
                    self.inside_parameter(argument, path.child(part));
                }
            }
            Type::Function(_, parameters, result) => {
                self.parameters(parameters, &path);
                self.inside_parameter(result, path.result());
            }
            _ => {}
        }
    }

    fn parameters(&mut self, parameters: &[Type], path: &TypePath) {
        for (part, parameter) in parameters.iter().enumerate() {
            self.inside_parameter(parameter, path.child(part));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::WrappedTextSlots;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::ownership::text::slot::Slot;
    use crate::ownership::text::slot_owner::SlotOwner;
    use crate::ownership::text::type_path::TypePath;
    use crate::types::Type;

    struct Slots;

    impl Slots {
        const PARAMETER: BindingId = BindingId::from_index(0);
        const WRAPPER: BindingId = BindingId::from_index(1);

        fn text() -> Type {
            Type::shared(Type::Primitive(PrimitiveType::String))
        }

        fn function(parameters: Vec<Type>, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, parameters, Box::new(result))
        }

        fn of(ty: Type) -> WrappedTextSlots {
            let mut positions = WrappedTextSlots::default();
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
        let positions = Slots::of(Slots::function(vec![Slots::text()], Type::unit()));
        assert!(positions.wraps(&Slots::parameter(vec![0])));
        assert!(!positions.wraps(&Slots::parameter(vec![1])));
        assert!(!positions.wraps(&Slots::parameter(Vec::new())));
    }

    #[test]
    fn a_function_reached_through_a_result_or_a_type_argument_is_wrapped() {
        let inner = Slots::function(vec![Slots::text()], Type::unit());
        let returned = Slots::of(Slots::function(Vec::new(), inner.clone()));
        let held = Slots::of(Type::shared(Type::Named(Slots::WRAPPER, vec![inner])));
        assert!(returned.wraps(&Slots::parameter(vec![TypePath::RESULT, 0])));
        assert!(held.wraps(&Slots::parameter(vec![0, 0])));
        assert!(!held.wraps(&Slots::parameter(vec![1, 0])));
    }

    #[test]
    fn text_anywhere_inside_a_function_parameter_is_wrapped() {
        let payload = Type::Named(Slots::WRAPPER, vec![Slots::text()]);
        let callback = Slots::function(vec![Slots::text()], Slots::text());
        let positions = Slots::of(Slots::function(
            vec![payload, Slots::function(vec![callback], Type::unit())],
            Type::unit(),
        ));
        assert!(positions.wraps(&Slots::parameter(vec![0, 0])));
        assert!(positions.wraps(&Slots::parameter(vec![1, 0, 0])));
        assert!(positions.wraps(&Slots::parameter(vec![1, 0, TypePath::RESULT])));
    }

    #[test]
    fn a_slot_that_is_no_function_parameter_is_not_wrapped() {
        let positions = Slots::of(Slots::text());
        let local = Slots::slot(SlotOwner::Local(Slots::PARAMETER), vec![0]);
        assert!(!positions.wraps(&Slots::parameter(vec![0])));
        assert!(!positions.wraps(&local));
    }
}
