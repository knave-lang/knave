use std::borrow::Borrow;

use super::bound_closures::BoundClosures;
use super::closure_copying::ClosureCopying;
use super::closure_values::ClosureValues;
use crate::core::BindingId;
use crate::ownership::captured_extent::CapturedExtent;
use crate::ownership::captured_reads::{CapturedRead, CapturedReads};
use crate::ownership::instantiated_copies::InstantiatedCopies;
use crate::ownership::matched_place::MatchedPlace;
use crate::ownership::part_types::PartTypes;
use crate::ownership::tested_parts::TestedParts;
use crate::types::{ClosureKind, Copying, FieldPlace, Type, TypedExpr, TypedLambda, TypedMatch};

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
        (CapturedReads::of(closure).iter())
            .map(|captured| self.of_captured(captured))
            .max()
            .unwrap_or_default()
    }

    fn of_captured(&self, captured: &CapturedRead<'_>) -> Copying {
        let taken = match captured.extent {
            CapturedExtent::Updated(_) => Copying::Copies,
            CapturedExtent::Matched(matched) if !matched.value.ty.is_reference() => {
                self.of_tested_parts(matched)
            }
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
        part.min(self.of_binding(place.root, place.root_type))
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

    pub(in crate::ownership) fn of_binding(&self, binding: BindingId, ty: &Type) -> Copying {
        if !matches!(ty, Type::Function(..)) {
            return self
                .copy
                .of_type(self.bound.held_type(binding).unwrap_or(ty));
        }
        if self.bound.is_kept(binding) {
            return Copying::Moves;
        }
        ClosureCopying::of(self.values.binding_kinds(binding)).when_passed()
    }

    pub(in crate::ownership) fn is_moved_unless_called(&self, binding: BindingId) -> bool {
        let kinds = self.values.binding_kinds(binding);
        let is_moved = self.bound.is_kept(binding) || kinds.captures() != Copying::Copies;
        is_moved && kinds.named() != ClosureKind::FnOnce
    }
}
