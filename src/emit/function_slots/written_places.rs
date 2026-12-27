use super::slot_arena::SlotArena;
use super::slot_entries::SlotEntries;
use super::slot_entry::{SlotSource, TypeReach};
use super::slot_type::SlotType;
use super::slot_view::SlotView;
use crate::types::{Type, TypeVar, TypedLambda};

pub(super) struct WrittenPlaces<'s> {
    slots: &'s mut SlotArena,
}

impl<'s> WrittenPlaces<'s> {
    pub(super) fn new(slots: &'s mut SlotArena) -> Self {
        Self { slots }
    }

    pub(super) fn write_parameters(&mut self, lambda: &TypedLambda, places: &[Type]) {
        for (param, place) in lambda.params.iter().zip(places) {
            self.write(place, &param.ty);
        }
    }

    pub(super) fn write(&mut self, place: &Type, written: &Type) {
        match (place, written) {
            (Type::Var(slot), Type::Function(..)) => {
                let pointer = SlotSource::Known(SlotType::Pointer);
                self.slots.enter(*slot, pointer, TypeReach::Written);
            }
            _ => (place.parts().into_iter().zip(written.parts()))
                .for_each(|(place, written)| self.write(place, written)),
        }
    }

    pub(super) fn bind_let(&mut self, shape: &Type, reach: TypeReach) {
        let TypeReach::Let(local) = reach else {
            return;
        };
        for slot in self.empty_slots(shape) {
            (self.slots.get_mut(slot)).enter(SlotEntries::of_empty_let(local));
        }
    }

    fn empty_slots(&self, shape: &Type) -> Vec<TypeVar> {
        (SlotView::slots_in(shape).into_iter())
            .filter(|slot| self.slots.get(*slot).entries().is_empty())
            .collect()
    }
}
