use super::known_function::KnownFunction;
use super::slot_entries::SlotEntries;
use super::slot_place::SlotPlace;

#[derive(Default)]
pub(super) struct FunctionSlot {
    place: SlotPlace,
    known: KnownFunction,
    entries: SlotEntries,
}

impl FunctionSlot {
    pub(super) fn new(place: SlotPlace, known: KnownFunction) -> Self {
        Self {
            place,
            known,
            entries: SlotEntries::default(),
        }
    }

    pub(super) fn absorb(&mut self, other: Self) {
        self.enter(other.entries);
        self.learn(other.known);
    }

    pub(super) fn enter(&mut self, entries: SlotEntries) {
        self.entries.absorb(entries);
    }

    pub(super) fn learn(&mut self, known: KnownFunction) {
        self.known.learn(known);
    }

    pub(super) fn place(&self) -> &SlotPlace {
        &self.place
    }

    pub(super) fn known(&self) -> &KnownFunction {
        &self.known
    }

    pub(super) fn entries(&self) -> &SlotEntries {
        &self.entries
    }
}
