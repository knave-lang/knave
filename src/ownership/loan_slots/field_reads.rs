use std::iter;
use std::rc::Rc;

use super::added_reference::AddedReference;
use super::part_links::PartLinks;
use super::part_moves::PartMoves;
use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::slot_path::SlotPath;
use super::slot_step::SlotStep;
use super::stored_parts::StoredParts;
use super::type_slots::TypeSlots;
use crate::core::{FieldLabel, FieldSpelling, ReferenceKind};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct FieldReads<'p> {
    parts: PartLinks<'p>,
    stored: StoredParts<'p>,
}

impl<'p> From<PartLinks<'p>> for FieldReads<'p> {
    fn from(parts: PartLinks<'p>) -> Self {
        let types = parts.program().declarations.types();
        Self {
            parts,
            stored: StoredParts::new(types),
        }
    }
}

impl<'p> FieldReads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self::from(PartLinks::new(program, TypeSlots::new(program)))
    }

    pub fn parts(&self) -> &PartLinks<'p> {
        &self.parts
    }

    pub fn reads_through_a_stored_reference(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stored.are_references_in(&owner.ty, label)
                    || self.reads_through_a_stored_reference(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    pub fn added_reference(&self, read: &TypedExpr) -> AddedReference {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let added = (self.stored).reference_added_by(&read.ty, (&owner.ty, label));
                self.parts.slots().detail().reference_shown(added)
            }
            _ => AddedReference::None,
        }
    }

    pub fn stored_references(&self, place: &TypedExpr) -> Vec<ReferenceKind> {
        let mut crossed: Vec<ReferenceKind> = Self::references_of(&place.ty).collect();
        if self.added_reference(place) == AddedReference::ToTheField {
            crossed.remove(0);
        } else if let Some(stored) = crossed.first_mut().filter(|_| self.stores_a_mut(place)) {
            *stored = ReferenceKind::Mutable;
        }
        crossed
    }

    fn stores_a_mut(&self, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stored.are_references_in(&owner.ty, label)
                    && !self.stored.are_shared_in(&owner.ty, label)
            }
            _ => false,
        }
    }

    pub fn copies_a_reference(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stored.are_shared_in(&owner.ty, label)
            }
            _ => false,
        }
    }

    pub fn field_moves(&self, owner: &Type, label: &FieldLabel) -> Rc<PartMoves> {
        if !self.parts.slots().detail().tells_parts_apart() {
            return Rc::new(PartMoves::in_place());
        }
        if let FieldSpelling::Pair(position) = label.spelling {
            return Rc::new(PartMoves::from(Self::into_argument(position.index())));
        }
        match self.stored.struct_behind(owner) {
            Some(structure) => self.parts.field_moves(structure, &label.name),
            None => Rc::new(PartMoves::everywhere()),
        }
    }

    fn into_argument(index: usize) -> SlotLinks {
        let argument = SlotPath::TOP.step(SlotStep::Argument(index)).path();
        SlotMove::subtree(SlotPath::TOP, argument).into()
    }

    fn references_of(ty: &Type) -> impl Iterator<Item = ReferenceKind> {
        iter::successors(Self::reference(ty), |(_, referent)| {
            Self::reference(referent)
        })
        .map(|(kind, _)| kind)
    }

    fn reference(ty: &Type) -> Option<(ReferenceKind, &Type)> {
        match ty {
            Type::Ref(_, referent) => Some((ReferenceKind::Shared, referent)),
            Type::Mut(_, referent) => Some((ReferenceKind::Mutable, referent)),
            _ => None,
        }
    }
}
