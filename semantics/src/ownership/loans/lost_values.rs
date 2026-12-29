use rustc_hash::FxHashMap;

use super::held_value::{HeldRole, HeldValue};
use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

pub struct LostValues {
    slots: FxHashMap<BindingId, LostSlots>,
}

impl LostValues {
    pub fn within(regions: &ValueRegions, lost: FxHashMap<BindingId, LostSlots>) -> Self {
        let mut values = Self { slots: lost };
        while values.spread(regions) {}
        values
    }

    pub fn bindings(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.slots.keys().copied()
    }

    pub fn reach(&self, held: &Holdings) -> bool {
        !held.lost().is_empty()
            || held
                .known()
                .values()
                .any(|value| !self.placed(value).is_empty())
    }

    fn spread(&mut self, regions: &ValueRegions) -> bool {
        let missing: Vec<(BindingId, LostSlots)> = regions
            .flows()
            .map(|(binding, source)| (binding, self.placed(source)))
            .filter(|(binding, lost)| !self.include(*binding, lost))
            .collect();
        for (binding, lost) in &missing {
            self.slots.entry(*binding).or_default().extend(lost);
        }
        !missing.is_empty()
    }

    fn include(&self, binding: BindingId, lost: &LostSlots) -> bool {
        lost.is_empty() || (self.slots.get(&binding)).is_some_and(|known| known.include(lost))
    }

    fn placed(&self, value: HeldValue) -> LostSlots {
        match self.slots.get(&value.binding()) {
            Some(lost) if value.role() == HeldRole::Value => lost.moved(&value.placement().into()),
            _ => LostSlots::default(),
        }
    }
}
