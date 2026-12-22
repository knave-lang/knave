use std::borrow::Cow;

use super::crossed_layers::CrossedLayers;
use super::holdings::Holdings;
use crate::core::{FieldLabel, FieldSpelling};
use crate::ownership::call_ties::CallTies;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct StoredReferences<'r> {
    program: &'r TypedProgram,
    ties: &'r dyn CallTies,
}

impl<'r> StoredReferences<'r> {
    pub fn new(program: &'r TypedProgram, ties: &'r dyn CallTies) -> Self {
        Self { program, ties }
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
        let kept = self.lent_by(read, held);
        if self.are_borrowed_by(read) {
            kept
        } else {
            self.layers_crossed_by(read).dropped_from(kept)
        }
    }

    pub fn lent_by(&self, place: &TypedExpr, held: Holdings) -> Holdings {
        if self.keep_every_borrow_along(place) {
            held
        } else {
            Holdings::default()
        }
    }

    pub fn held_by_part<'h>(
        &self,
        part: &Type,
        whole: &Type,
        held: &'h Holdings,
    ) -> Cow<'h, Holdings> {
        if self.ties.part_keeps_every_borrow(part, whole) {
            Cow::Borrowed(held)
        } else {
            Cow::Owned(Holdings::default())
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

    fn keep_every_borrow_along(&self, read: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &read.kind else {
            return true;
        };
        self.ties
            .part_keeps_every_borrow(self.part_read_by(read), Self::behind_references(&owner.ty))
            && self.keep_every_borrow_along(owner)
    }

    fn part_read_by<'e>(&self, read: &'e TypedExpr) -> &'e Type {
        match &read.ty {
            Type::Ref(_, part) if self.are_borrowed_by(read) => part,
            part => part,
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
