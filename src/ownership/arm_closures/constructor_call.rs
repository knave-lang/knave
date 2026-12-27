use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use super::passed_shapes::PassedShapes;
use super::stored_functions::StoredFunctions;
use crate::ownership::slots::DeclaredSlots;
use crate::types::{StoringConstructor, Type};

pub struct ConstructorCall<'c, 'p, 'd> {
    constructor: StoringConstructor<'c>,
    parameters: &'c [Type],
    functions: StoredFunctions<'p, 'd>,
}

impl<'c, 'p, 'd> ConstructorCall<'c, 'p, 'd> {
    pub fn new(
        constructor: StoringConstructor<'c>,
        parameters: &'c [Type],
        functions: StoredFunctions<'p, 'd>,
    ) -> Self {
        Self {
            constructor,
            parameters,
            functions,
        }
    }

    pub fn built(
        &self,
        slots: &DeclaredSlots<'_>,
        passed: &PassedShapes<'_, 'p>,
    ) -> ClosureShape<'p> {
        let owner = self.constructor.owner();
        let mut held: Vec<_> = (self.constructor.stored_positions())
            .filter_map(|(label, position)| {
                let stored = self.stored(position, passed)?;
                Some((slots.field_position(owner, label)?, stored))
            })
            .collect();
        held.sort_by_key(|(_, shape)| !Self::has_a_type_of_its_own(shape));
        (slots.of_struct(owner)).map_or(ClosureShape::Unknown, |types| {
            DeclaredShapes::new(types).holding(held.into_iter())
        })
    }

    fn stored(&self, position: usize, passed: &PassedShapes<'_, 'p>) -> Option<ClosureShape<'p>> {
        let parameter = self.parameters.get(position)?;
        let (argument, shape) = passed.at(position)?;
        Some(
            if parameter.holds_function() && self.functions.may_enter_in(argument) {
                self.functions.kept(shape, parameter)
            } else {
                shape.clone()
            },
        )
    }

    fn has_a_type_of_its_own(shape: &ClosureShape<'p>) -> bool {
        (shape.function()).is_some_and(|function| !function.becomes_a_pointer())
    }
}
