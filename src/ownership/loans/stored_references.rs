use std::borrow::Cow;

use super::crossed_layers::CrossedLayers;
use super::declared_parts::DeclaredParts;
use super::holdings::Holdings;
use super::lent_owner::LentOwner;
use super::shared_layers::SharedLayers;
use super::stored_parts::StoredParts;
use crate::ownership::kept_borrows::KeptBorrows;
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct StoredReferences<'r> {
    parts: StoredParts<'r>,
    shared: SharedLayers<'r>,
    declared: DeclaredParts<'r>,
    kept: &'r dyn KeptBorrows,
    one_lifetime: &'r OneLifetimeStructs<'r>,
}

impl<'r> StoredReferences<'r> {
    pub fn new(
        program: &'r TypedProgram,
        kept: &'r dyn KeptBorrows,
        one_lifetime: &'r OneLifetimeStructs<'r>,
    ) -> Self {
        Self {
            parts: StoredParts::new(program.declarations.types()),
            shared: SharedLayers::new(program),
            declared: DeclaredParts::new(program, kept),
            kept,
            one_lifetime,
        }
    }

    pub fn parts(&self) -> &StoredParts<'r> {
        &self.parts
    }

    pub fn type_of_the_place<'e>(&self, place: &'e TypedExpr) -> &'e Type {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if !self.parts.are_read_through(owner) =>
            {
                self.part_read_by(place)
            }
            _ => &place.ty,
        }
    }

    pub fn held_by(&self, read: &TypedExpr, held: Holdings) -> Holdings {
        if self.are_borrowed_by(read) {
            let held = held.moved(&self.declared.read_along(read));
            self.owner_lending(read, held).held()
        } else {
            self.copied_from(read, held)
        }
    }

    pub fn held_by_a_borrow_of(&self, place: &TypedExpr, held: Holdings) -> Holdings {
        match place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                let held = held.moved(&self.declared.read_along(place));
                self.owner_lending(place, held).held_by_a_borrow()
            }
            TypedExprKind::Deref(ref reference) => {
                LentOwner::new(&reference.ty, held).held_by_a_borrow()
            }
            _ => held.within(),
        }
    }

    pub fn copied_from(&self, place: &TypedExpr, held: Holdings) -> Holdings {
        self.copied_part(place, held.moved(&self.declared.read_along(place)))
    }

    fn copied_part(&self, place: &TypedExpr, held: Holdings) -> Holdings {
        if self.keep_every_borrow_along(place) {
            self.reached_through(place, held)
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
        if self.kept.part_keeps_every_borrow(part, whole) {
            Cow::Borrowed(held)
        } else {
            Cow::Owned(Holdings::default())
        }
    }

    fn owner_lending(&self, place: &TypedExpr, held: Holdings) -> LentOwner {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &place.kind else {
            return LentOwner::new(Self::type_at_the_root(place), held);
        };
        let lending = if self.are_copied_as_a_reference(owner) {
            LentOwner::new(&owner.ty, self.copied_part(owner, held))
        } else {
            self.owner_lending(owner, held)
        };
        if self.keeps_every_borrow_of(owner, place) {
            lending
        } else {
            lending.without_its_contents()
        }
    }

    fn type_at_the_root(place: &TypedExpr) -> &Type {
        match &place.kind {
            TypedExprKind::Deref(reference) => &reference.ty,
            _ => &place.ty,
        }
    }

    fn are_copied_as_a_reference(&self, owner: &TypedExpr) -> bool {
        matches!(
            (&owner.kind, &owner.ty),
            (
                TypedExprKind::Struct(TypedStructExpr::Field(..)),
                Type::Ref(..)
            )
        ) && !self.are_borrowed_by(owner)
    }

    fn reached_through(&self, read: &TypedExpr, held: Holdings) -> Holdings {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &read.kind else {
            return CrossedLayers::by_reading(Self::type_at_the_root(read), &read.ty)
                .dropped_from(held);
        };
        let behind = (self.layers_of(owner)).dropped_from(self.reached_through(owner, held));
        if !self.are_borrowed_by(read) && self.share_one_lifetime_in(&owner.ty) {
            self.shared.each_holding(&read.ty, behind)
        } else {
            behind
        }
    }

    fn share_one_lifetime_in(&self, owner: &Type) -> bool {
        (self.parts.struct_behind(owner))
            .is_some_and(|structure| self.one_lifetime.include(structure))
    }

    fn layers_of(&self, value: &TypedExpr) -> CrossedLayers {
        if self.are_borrowed_by(value) {
            CrossedLayers::default()
        } else {
            CrossedLayers::of(&value.ty)
        }
    }

    fn keep_every_borrow_along(&self, read: &TypedExpr) -> bool {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &read.kind else {
            return true;
        };
        self.keeps_every_borrow_of(owner, read) && self.keep_every_borrow_along(owner)
    }

    fn keeps_every_borrow_of(&self, owner: &TypedExpr, read: &TypedExpr) -> bool {
        self.kept.part_keeps_every_borrow(
            self.part_read_by(read),
            StoredParts::behind_references(&owner.ty),
        )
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
                if read.ty.is_reference() && !self.parts.are_shared_in(&owner.ty, label)
        )
    }
}
