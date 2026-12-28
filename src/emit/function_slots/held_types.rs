use rustc_hash::{FxHashMap, FxHashSet};

use super::closure_origin::ClosureOrigin;
use super::function_slot::FunctionSlot;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};
use super::slot_type::SlotType;
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use crate::types::TypeVar;

pub(super) struct HeldTypes<'s> {
    slots: &'s SlotArena,
    sites: &'s WrittenSites,
    settled_functions: FxHashSet<TypeVar>,
    held: FxHashMap<TypeVar, SlotType>,
}

impl<'s> HeldTypes<'s> {
    pub(super) fn filled(
        slots: &'s SlotArena,
        sites: &'s WrittenSites,
        settled_functions: FxHashSet<TypeVar>,
    ) -> Self {
        let mut types = Self {
            slots,
            sites,
            settled_functions,
            held: FxHashMap::default(),
        };
        types.raise_all();
        types.mark_empty_slots();
        types.raise_all();
        types
    }

    fn raise_all(&mut self) {
        while self.raises_one() {}
    }

    fn raises_one(&mut self) -> bool {
        let mut raises = false;
        for (id, slot) in self.slots.all() {
            if let Some(held) = self.joined(id, slot) {
                raises |= self.raise(id, held);
            }
        }
        raises
    }

    fn raise(&mut self, id: TypeVar, held: SlotType) -> bool {
        let known = self.held.get(&id).copied();
        let raised = known.map_or(held, |known| known.joined(held));
        self.held.insert(id, raised);
        known != Some(raised)
    }

    fn mark_empty_slots(&mut self) {
        for (id, slot) in self.slots.all() {
            if slot.entries().is_empty() {
                self.held.entry(id).or_insert(SlotType::Unknown);
            }
        }
    }

    fn joined(&self, id: TypeVar, slot: &FunctionSlot) -> Option<SlotType> {
        if self.is_typed_by_a_let(slot) {
            return Some(SlotType::Pointer);
        }
        (slot.entries().all().iter())
            .filter_map(|entry| {
                self.settled_function(id, entry)
                    .or_else(|| self.entered(entry))
            })
            .reduce(SlotType::joined)
    }

    fn settled_function(&self, id: TypeVar, entry: &SlotEntry) -> Option<SlotType> {
        match entry.source {
            SlotSource::Known(SlotType::TakesFunction(function))
                if self.settled_functions.contains(&id) =>
            {
                Some(SlotType::Named(function))
            }
            _ => None,
        }
    }

    fn is_typed_by_a_let(&self, slot: &FunctionSlot) -> bool {
        (slot.entries().empty_lets().iter()).any(|empty| self.sites.has_let(empty.local()))
    }

    pub(super) fn shared_results(&self) -> Vec<BindingId> {
        (self.slots.all())
            .flat_map(|(id, slot)| (slot.entries().all().iter()).map(move |entry| (id, entry)))
            .filter_map(|(id, entry)| self.shared_result(id, entry))
            .collect()
    }

    fn shared_result(&self, slot: TypeVar, entry: &SlotEntry) -> Option<BindingId> {
        match self.held_by(entry.source)? {
            held @ SlotType::Returned(function) if self.get(slot) != Some(held) => Some(function),
            _ => None,
        }
    }

    pub(super) fn needs_type(&self, slot: TypeVar) -> bool {
        matches!(
            self.get(slot),
            Some(SlotType::Pointer | SlotType::TakesFunction(_) | SlotType::TakeFunctions)
        )
    }

    pub(super) fn is_a_lending_closure(&self, entry: &SlotEntry) -> bool {
        matches!(self.entered(entry), Some(SlotType::LendingClosure(_)))
    }

    pub(super) fn is_settled(&self, entry: &SlotEntry) -> bool {
        self.entered(entry) == Some(SlotType::Pointer)
    }

    fn entered(&self, entry: &SlotEntry) -> Option<SlotType> {
        let held = self.held_by(entry.source)?;
        let takes_the_type = match held {
            SlotType::Captured | SlotType::Returned(_) => false,
            SlotType::LendingClosure(_) => {
                ClosureOrigin::new(self.slots).takes_a_signature_at(entry)
            }
            _ => true,
        };
        Some(if takes_the_type && self.is_typed(entry.reach) {
            SlotType::Pointer
        } else {
            held
        })
    }

    fn held_by(&self, source: SlotSource) -> Option<SlotType> {
        match source {
            SlotSource::Known(held) => Some(held),
            SlotSource::Slot(value) => self.get(value),
        }
    }

    fn is_typed(&self, reach: TypeReach) -> bool {
        match reach {
            TypeReach::Let(local) => self.sites.has_let(local),
            TypeReach::Assigned | TypeReach::Written => true,
            TypeReach::Open | TypeReach::OpaqueResult | TypeReach::AfterSibling => false,
        }
    }

    pub(super) fn get(&self, slot: TypeVar) -> Option<SlotType> {
        self.held.get(&self.slots.find(slot)).copied()
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::HeldTypes;
    use crate::core::BindingId;
    use crate::emit::function_slots::function_slot::FunctionSlot;
    use crate::emit::function_slots::slot_arena::SlotArena;
    use crate::emit::function_slots::slot_entry::{SlotSource, TypeReach};
    use crate::emit::function_slots::slot_type::SlotType;
    use crate::emit::function_slots::written_sites::WrittenSites;
    use crate::types::TypeVar;

    struct RingFixture {
        slots: SlotArena,
        sites: WrittenSites,
        ring: [TypeVar; 3],
    }

    impl RingFixture {
        const REACHES: [TypeReach; 3] = [
            TypeReach::Open,
            TypeReach::Assigned,
            TypeReach::AfterSibling,
        ];

        fn new(held: [SlotType; 3]) -> Self {
            let mut slots = SlotArena::default();
            let ring = held.map(|_| slots.add(FunctionSlot::default()));
            for (position, (held, reach)) in held.into_iter().zip(Self::REACHES).enumerate() {
                let next = SlotSource::Slot(ring[(position + 1) % ring.len()]);
                slots.enter(ring[position], next, reach);
                slots.enter(ring[position], SlotSource::Known(held), TypeReach::Open);
            }
            Self {
                slots,
                sites: WrittenSites::default(),
                ring,
            }
        }

        fn of_every_triple() -> Vec<Self> {
            let kinds = [
                Self::function(1),
                Self::function(2),
                SlotType::Pointer,
                SlotType::LendingClosure(1),
                SlotType::Returned(BindingId::from_index(3)),
            ];
            (kinds.iter())
                .flat_map(|first| kinds.iter().map(move |second| (*first, *second)))
                .flat_map(|(first, second)| kinds.map(|third| Self::new([first, second, third])))
                .collect()
        }

        fn unfilled(&self) -> HeldTypes<'_> {
            HeldTypes {
                slots: &self.slots,
                sites: &self.sites,
                settled_functions: FxHashSet::from_iter([self.ring[0]]),
                held: FxHashMap::default(),
            }
        }

        fn held(&self, types: &HeldTypes) -> [Option<SlotType>; 3] {
            self.ring.map(|slot| types.get(slot))
        }

        fn moves_only_up(&self, types: &mut HeldTypes) -> bool {
            let before = self.held(types);
            let raises = types.raises_one();
            for (before, after) in before.into_iter().zip(self.held(types)) {
                let joined = before.map_or(after, |before| after.map(|after| before.joined(after)));
                assert!(joined == after);
            }
            raises
        }

        fn function(position: u32) -> SlotType {
            SlotType::TakesFunction(BindingId::from_index(position))
        }
    }

    #[test]
    fn a_step_never_moves_a_slot_down() {
        for fixture in RingFixture::of_every_triple() {
            let mut types = fixture.unfilled();
            while fixture.moves_only_up(&mut types) {}
        }
    }

    #[test]
    fn functions_that_take_a_function_and_go_round_a_ring_need_a_type() {
        let fixture = RingFixture::new([1, 2, 3].map(RingFixture::function));
        let types = HeldTypes::filled(&fixture.slots, &fixture.sites, FxHashSet::default());
        assert!(fixture.ring.iter().all(|slot| types.needs_type(*slot)));
    }

    #[test]
    fn a_raise_keeps_the_higher_type_that_a_slot_holds() {
        let fixture = RingFixture::new([1, 2, 3].map(RingFixture::function));
        let mut types = fixture.unfilled();
        let slot = fixture.ring[0];
        assert!(types.raise(slot, SlotType::Captured));
        assert!(!types.raise(slot, SlotType::Pointer));
        assert!(types.get(slot) == Some(SlotType::Captured));
    }

    #[test]
    fn a_slot_that_reads_an_empty_slot_is_unknown() {
        let mut slots = SlotArena::default();
        let [empty, reader] = [(); 2].map(|()| slots.add(FunctionSlot::default()));
        slots.enter(reader, SlotSource::Slot(empty), TypeReach::Open);
        let sites = WrittenSites::default();
        let types = HeldTypes::filled(&slots, &sites, FxHashSet::default());
        assert!(types.get(reader) == Some(SlotType::Unknown));
    }
}
