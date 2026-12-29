use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::lost_slots::LostSlots;
use super::owned_locals::OwnedLocals;
use super::pending_values::PendingValues;
use super::point_id::PointId;
use super::recorded_definitions::RecordedDefinitions;
use super::value_regions::ValueRegions;
use crate::core::BindingId;

#[derive(Default)]
pub struct LocalValues {
    regions: ValueRegions,
    definitions: RecordedDefinitions,
    lost: FxHashMap<BindingId, LostSlots>,
    pending: PendingValues,
}

pub struct ResolvedLocals {
    pub regions: ValueRegions,
    pub definitions: RecordedDefinitions,
    pub lost: FxHashMap<BindingId, LostSlots>,
}

impl LocalValues {
    pub fn owned(&mut self) -> &mut OwnedLocals {
        self.definitions.locals()
    }

    pub fn define(&mut self, point: PointId, binding: BindingId, held: &Holdings) {
        self.regions.flow_into(binding, held);
        self.definitions.record(point, binding, held);
        let lost = held.lost();
        if !lost.is_empty() {
            self.lost.entry(binding).or_default().extend(lost);
        }
    }

    pub fn pending(&mut self) -> &mut PendingValues {
        &mut self.pending
    }

    pub fn resolved(self) -> ResolvedLocals {
        ResolvedLocals {
            regions: self.regions.resolved(),
            definitions: self.definitions,
            lost: self.lost,
        }
    }
}
