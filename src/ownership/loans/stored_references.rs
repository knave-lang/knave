use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use crate::core::{FieldLabel, FieldSpelling};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct StoredReferences<'r> {
    program: &'r TypedProgram,
}

impl<'r> StoredReferences<'r> {
    pub fn new(program: &'r TypedProgram) -> Self {
        Self { program }
    }

    pub fn are_read_through(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.are_stored_in(&owner.ty, label) || self.are_read_through(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    pub fn held_by(&self, read: &TypedExpr, held: Holdings) -> Holdings {
        if self.are_borrowed_by(read) {
            held
        } else {
            self.layers_crossed_by(read).dropped_from(held)
        }
    }

    pub fn layers_crossed_by(&self, read: &TypedExpr) -> CrossedLayers {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.layers_above(owner),
            _ => CrossedLayers::default(),
        }
    }

    fn layers_above(&self, owner: &TypedExpr) -> CrossedLayers {
        match &owner.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(_, label)) => self
                .layers_crossed_by(owner)
                .joined(self.layers_of_a_pair_part(owner, label)),
            _ => CrossedLayers::of(&owner.ty),
        }
    }

    fn layers_of_a_pair_part(&self, part: &TypedExpr, label: &FieldLabel) -> CrossedLayers {
        match label.spelling {
            FieldSpelling::Pair(_) if !self.are_borrowed_by(part) => CrossedLayers::of(&part.ty),
            _ => CrossedLayers::default(),
        }
    }

    fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }

    fn are_borrowed_by(&self, read: &TypedExpr) -> bool {
        matches!(
            &read.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if read.ty.is_reference() && !self.are_stored_in(&owner.ty, label)
        )
    }

    fn are_stored_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        match (label.spelling, Self::behind_references(owner)) {
            (FieldSpelling::Pair(position), Type::Named(_, parts)) => {
                position.part_of(parts).is_some_and(Type::is_reference)
            }
            _ => self.are_stored_in_a_struct(owner, &label.name),
        }
    }

    fn are_stored_in_a_struct(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }
}
