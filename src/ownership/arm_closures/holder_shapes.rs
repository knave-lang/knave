use super::closure_shape::ClosureShape;
use super::declared_shapes::DeclaredShapes;
use crate::core::{BindingId, FieldLabel, FieldSpelling};
use crate::ownership::slots::DeclaredSlots;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};

pub struct HolderShapes<'p> {
    program: &'p TypedProgram,
    slots: DeclaredSlots<'p>,
}

impl<'p> HolderShapes<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            slots: DeclaredSlots::new(program),
        }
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
            .filter_map(|(label, shape)| Some((self.slots.field_position(owner, label)?, shape)))
            .collect();
        (self.slots.of_struct(owner)).map_or(ClosureShape::Unknown, |slots| {
            DeclaredShapes::new(slots).updating(updated, written)
        })
    }

    pub fn variant(
        &self,
        variant: BindingId,
        held: Vec<(usize, ClosureShape<'p>)>,
    ) -> ClosureShape<'p> {
        (self.slots.of_variant(variant)).map_or(ClosureShape::Unknown, |slots| {
            DeclaredShapes::new(slots).holding(held.into_iter())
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
                let position = self.slots.field_position(owner, label)?;
                let slots = self.slots.of_struct(owner)?;
                Some(DeclaredShapes::new(slots).slot_of(shape, position))
            })
            .unwrap_or(ClosureShape::Unknown)
    }

    pub fn written_local(
        &self,
        place: &TypedExpr,
        shape: ClosureShape<'p>,
    ) -> Option<(BindingId, ClosureShape<'p>)> {
        match &place.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some((*local, shape)),
            TypedExprKind::Struct(TypedStructExpr::Field(holder, label)) => {
                self.written_local(holder, self.around(&holder.ty, label, shape))
            }
            _ => None,
        }
    }

    fn around(
        &self,
        holder: &Type,
        label: &FieldLabel,
        part: ClosureShape<'p>,
    ) -> ClosureShape<'p> {
        let Type::Named(owner, arguments) = holder.referent() else {
            return ClosureShape::Unknown;
        };
        let FieldSpelling::Pair(position) = label.spelling else {
            return self.new_struct(*owner, vec![(label, part)]);
        };
        let mut parts = vec![ClosureShape::Unknown; arguments.len()];
        parts[position.index()] = part;
        ClosureShape::holder(*owner, parts)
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
