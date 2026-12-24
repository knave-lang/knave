use super::closure_shape::ClosureShape;
use super::shape_bindings::ShapeBindings;
use crate::core::{BindingId, BindingKind, FieldLabel, VariantInfo};
use crate::types::{GenericParam, Type, TypedProgram};

pub struct DeclaredShapes<'d> {
    owner: BindingId,
    params: &'d [GenericParam],
    slots: Vec<&'d Type>,
}

impl<'d> DeclaredShapes<'d> {
    pub fn of_struct(program: &'d TypedProgram, owner: BindingId) -> Option<Self> {
        let definition = program.declarations.types().structs().get(owner)?;
        Some(Self {
            owner,
            params: &definition.params,
            slots: definition.fields.iter().map(|(_, field)| field).collect(),
        })
    }

    pub fn of_variant(program: &'d TypedProgram, variant: BindingId) -> Option<Self> {
        let BindingKind::Variant(_, VariantInfo { owner, index, .. }) =
            program.bindings.get(variant).kind()
        else {
            return None;
        };
        let definition = program.declarations.types().enums().get(owner)?;
        Some(Self {
            owner,
            params: &definition.params,
            slots: definition.variants.get(index)?.payload_types(),
        })
    }

    pub fn position_of(
        program: &TypedProgram,
        owner: BindingId,
        label: &FieldLabel,
    ) -> Option<usize> {
        let definition = program.declarations.types().structs().get(owner)?;
        (definition.fields.iter()).position(|(declared, _)| *declared == label.name)
    }

    pub fn holding<'p>(
        &self,
        held: impl Iterator<Item = (usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        let mut bindings = ShapeBindings::new(ClosureShape::Unknown);
        for (position, shape) in held {
            if let Some(slot) = self.slots.get(position) {
                bindings.bind(slot, &shape);
            }
        }
        let parts = (self.params.iter()).map(|param| bindings.shape_of(param.id));
        ClosureShape::holder(self.owner, parts.collect())
    }

    pub fn updating<'p>(
        &self,
        updated: &ClosureShape<'p>,
        written: Vec<(usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        let kept: Vec<(usize, ClosureShape<'p>)> = (0..self.slots.len())
            .filter(|position| !written.iter().any(|(replaced, _)| replaced == position))
            .map(|position| (position, self.slot_of(updated, position)))
            .collect();
        self.holding(written.into_iter().chain(kept))
    }

    pub fn slot_of<'p>(&self, holder: &ClosureShape<'p>, position: usize) -> ClosureShape<'p> {
        let bindings = ShapeBindings::of_parameters(self.params, holder.parts_of(self.owner));
        (self.slots.get(position)).map_or(ClosureShape::Unknown, |slot| bindings.instantiate(slot))
    }
}
