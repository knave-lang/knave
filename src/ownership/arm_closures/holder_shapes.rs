use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::types::{Type, TypedProgram};

pub struct HolderShapes<'p> {
    program: &'p TypedProgram,
}

impl<'p> HolderShapes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub fn new_struct(
        &self,
        owner: BindingId,
        fields: Vec<(&FieldLabel, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        self.updated_struct(owner, &ClosureShape::Unknown, fields)
    }

    pub fn updated_struct(
        &self,
        owner: BindingId,
        updated: &ClosureShape<'p>,
        fields: Vec<(&FieldLabel, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        let written = (fields.into_iter())
            .filter_map(|(label, shape)| {
                Some((
                    DeclaredShapes::position_of(self.program, owner, label)?,
                    shape,
                ))
            })
            .collect();
        DeclaredShapes::of_struct(self.program, owner).map_or(ClosureShape::Unknown, |declared| {
            declared.updating(updated, written)
        })
    }

    pub fn variant(
        &self,
        variant: BindingId,
        held: Vec<(usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        DeclaredShapes::of_variant(self.program, variant)
            .map_or(ClosureShape::Unknown, |declared| {
                declared.holding(held.into_iter())
            })
    }

    pub fn field(
        &self,
        holder: &Type,
        label: &FieldLabel,
        shape: &ClosureShape<'p>,
    ) -> ClosureShape<'p> {
        if let FieldSpelling::Pair(position) = label.spelling {
            return shape.part_at(position);
        }
        let structs = self.program.declarations.types().structs();
        (structs.behind(holder))
            .and_then(|underlying| {
                let owner = underlying.binding;
                let position = DeclaredShapes::position_of(self.program, owner, label)?;
                Some(DeclaredShapes::of_struct(self.program, owner)?.slot_of(shape, position))
            })
            .unwrap_or(ClosureShape::Unknown)
    }

    pub fn part_of_type(holder: &Type, part: &Type, shape: &ClosureShape<'p>) -> ClosureShape<'p> {
        let Type::Named(owner, arguments) = holder else {
            return ClosureShape::Unknown;
        };
        (arguments.iter().zip(shape.parts_of(*owner)))
            .find(|(argument, _)| *argument == part)
            .map_or(ClosureShape::Unknown, |(_, held)| held.clone())
    }
}
