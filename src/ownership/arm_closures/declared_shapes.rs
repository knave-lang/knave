use super::closure_shape::ClosureShape;
use super::shape_bindings::ShapeBindings;
use crate::ownership::slots::SlotTypes;

pub struct DeclaredShapes<'d> {
    slots: SlotTypes<'d>,
}

impl<'d> DeclaredShapes<'d> {
    pub fn new(slots: SlotTypes<'d>) -> Self {
        Self { slots }
    }

    pub fn holding<'p>(
        &self,
        held: impl Iterator<Item = (usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        let mut bindings = ShapeBindings::new(ClosureShape::Unknown);
        for (position, shape) in held {
            if let Some(slot) = self.slots.types.get(position) {
                bindings.bind(slot, &shape);
            }
        }
        let parts = (self.slots.params.iter()).map(|param| bindings.shape_of(param.id));
        ClosureShape::holder(self.slots.owner, parts.collect())
    }

    pub fn updating<'p>(
        &self,
        updated: &ClosureShape<'p>,
        written: Vec<(usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        let kept: Vec<(usize, ClosureShape<'p>)> = (0..self.slots.types.len())
            .filter(|position| !written.iter().any(|(replaced, _)| replaced == position))
            .map(|position| (position, self.slot_of(updated, position)))
            .collect();
        self.holding(written.into_iter().chain(kept))
    }

    pub fn slot_of<'p>(&self, holder: &ClosureShape<'p>, position: usize) -> ClosureShape<'p> {
        let bindings =
            ShapeBindings::of_parameters(self.slots.params, holder.parts_of(self.slots.owner));
        (self.slots.types.get(position))
            .map_or(ClosureShape::Unknown, |slot| bindings.instantiate(slot))
    }
}
