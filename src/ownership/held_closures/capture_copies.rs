use std::borrow::Borrow;

use super::bound_closures::BoundClosures;
use super::closure_copying::ClosureCopying;
use super::closure_values::ClosureValues;
use crate::core::BindingId;
use crate::ownership::captured_extent::CapturedExtent;
use crate::ownership::captured_reads::{CapturedRead, CapturedReads};
use crate::ownership::carried_closures::ClosureHold;
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::loans::ValueUses;
use crate::ownership::matched_place::MatchedPlace;
use crate::ownership::part_types::PartTypes;
use crate::ownership::tested_parts::TestedParts;
use crate::types::{
    ClosureKind, Copying, FieldPlace, ReadUsage, Type, TypedExpr, TypedLambda, TypedMatch,
};

pub(in crate::ownership) struct CaptureCopies<'k> {
    values: ClosureValues<'k>,
    copy: &'k InstantiatedCopies<'k>,
    bound: BoundClosures<'k>,
}

impl<'k> CaptureCopies<'k> {
    pub(in crate::ownership) fn new(
        values: ClosureValues<'k>,
        copy: &'k InstantiatedCopies<'k>,
        bound: BoundClosures<'k>,
    ) -> Self {
        Self {
            values,
            copy,
            bound,
        }
    }

    pub(in crate::ownership) fn of_captures(&self, closure: &TypedLambda) -> Copying {
        if !closure.facts.is_move() {
            return Copying::Copies;
        }
        (CapturedReads::except(self.uses().unread_in(closure), closure).iter())
            .map(|captured| self.of_captured(captured))
            .max()
            .unwrap_or_default()
    }

    fn uses(&self) -> ValueUses<'k> {
        ValueUses::new(self.copy.program())
    }

    fn of_captured(&self, captured: &CapturedRead<'_>) -> Copying {
        let taken = match captured.extent {
            CapturedExtent::Updated(_) => Copying::Copies,
            CapturedExtent::Matched(matched) => self.of_tested_parts(matched),
            _ if captured.place.path.is_empty() => Copying::Moves,
            _ => self.copy.of_type(&self.captured_type(&captured.place)),
        };
        self.of_part(&captured.place, taken)
    }

    fn captured_type(&self, place: &FieldPlace) -> Type {
        let parts = PartTypes::new(self.copy.program().declarations.types());
        let root = self.bound.held_type(place.root).unwrap_or(place.root_type);
        let mut captured = root.clone();
        for label in &place.path {
            match parts.at(&captured, label) {
                Some(part) => captured = part,
                None => break,
            }
        }
        captured
    }

    fn of_tested_parts(&self, matched: &TypedMatch) -> Copying {
        let tested = MatchedPlace::of(matched, self.copy.program().declarations.types())
            .taken_when_tested(|part| self.copy.of_type(part) == Copying::Copies);
        (self.copy).of_parts(tested.iter().map(|part| &part.part_type))
    }

    pub(in crate::ownership) fn of_part(&self, place: &FieldPlace, part: Copying) -> Copying {
        part.min(self.of_binding(place.root, place.root_type, ReadUsage::Move))
    }

    pub(in crate::ownership) fn of_read(&self, read: &TypedExpr) -> Copying {
        let held = self.values.held_type(read);
        self.copy.of_type(held.as_ref().unwrap_or(&read.ty))
    }

    pub(in crate::ownership) fn of_matched_parts(
        &self,
        matched: &TypedMatch,
        bound: impl Iterator<Item = impl Borrow<Type>>,
    ) -> Copying {
        if TestedParts::move_in(matched, self.copy.program()) {
            return Copying::Moves;
        }
        self.copy.of_parts(bound)
    }

    pub(in crate::ownership) fn of_binding(
        &self,
        binding: BindingId,
        ty: &Type,
        usage: ReadUsage,
    ) -> Copying {
        match (usage, ty) {
            (ReadUsage::Borrow, _) => Copying::Copies,
            (_, Type::Function(..)) => self.of_closure(binding, usage),
            _ => (self.copy).of_type(self.bound.held_type(binding).unwrap_or(ty)),
        }
    }

    fn of_closure(&self, binding: BindingId, usage: ReadUsage) -> Copying {
        let kinds = ClosureCopying::of(self.values.binding_kinds(binding));
        match (self.bound.hold_on(binding), usage) {
            (ClosureHold::Kept, _) | (ClosureHold::Opaque, ReadUsage::Move) => Copying::Moves,
            (ClosureHold::Lent, ReadUsage::Move) => kinds.when_moved(),
            _ => kinds.when_read(),
        }
    }

    pub(in crate::ownership) fn is_moved_unless_called(&self, binding: BindingId) -> bool {
        let kinds = self.values.binding_kinds(binding);
        let is_moved =
            self.bound.hold_on(binding) != ClosureHold::Lent || kinds.captures() != Copying::Copies;
        is_moved && kinds.named() != ClosureKind::FnOnce
    }
}
