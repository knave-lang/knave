use super::closure_identity::ClosureIdentity;
use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use crate::ownership::slots::DeclaredSlots;
use crate::types::{StoringConstructor, Type};

pub struct ConstructorCall<'c, 'p> {
    constructor: StoringConstructor<'c>,
    parameters: &'c [Type],
    returned: ClosureShape<'p>,
}

impl<'c, 'p> ConstructorCall<'c, 'p> {
    pub fn new(
        constructor: StoringConstructor<'c>,
        parameters: &'c [Type],
        returned: ClosureShape<'p>,
    ) -> Self {
        Self {
            constructor,
            parameters,
            returned,
        }
    }

    pub fn built(
        &self,
        slots: &DeclaredSlots<'_>,
        passed: &[ClosureShape<'p>],
    ) -> ClosureShape<'p> {
        let owner = self.constructor.owner();
        let mut held: Vec<_> = (self.constructor.stored_positions())
            .filter_map(|(label, position)| {
                let stored = self.stored(position, passed.get(position)?)?;
                Some((slots.field_position(owner, label)?, stored))
            })
            .collect();
        held.sort_by_key(|(_, shape)| !Self::has_a_type_of_its_own(shape));
        (slots.of_struct(owner)).map_or(ClosureShape::Unknown, |types| {
            DeclaredShapes::new(types).holding(held.into_iter())
        })
    }

    fn stored(&self, position: usize, shape: &ClosureShape<'p>) -> Option<ClosureShape<'p>> {
        let parameter = self.parameters.get(position)?;
        Some(if parameter.holds_function() {
            self.kept(shape)
        } else {
            shape.clone()
        })
    }

    fn kept(&self, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        match shape {
            ClosureShape::Unknown => ClosureShape::Unknown,
            ClosureShape::Function(function) if function.becomes_a_pointer() => {
                ClosureShape::Function(ClosureIdentity::PlainFunction)
            }
            ClosureShape::Function(_) => self.returned.clone(),
            ClosureShape::Holder(owner, parts) => {
                let parts = parts.iter().map(|part| self.kept(part));
                ClosureShape::holder(*owner, parts.collect())
            }
        }
    }

    fn has_a_type_of_its_own(shape: &ClosureShape<'p>) -> bool {
        (shape.function()).is_some_and(|function| !function.becomes_a_pointer())
    }
}
