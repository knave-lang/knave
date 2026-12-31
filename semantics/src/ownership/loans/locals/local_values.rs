use rustc_hash::{FxHashMap, FxHashSet};

use super::defined_local::DefinedLocal;
use super::definition_kind::DefinitionKind;
use super::owned_locals::OwnedLocals;
use super::owned_types::OwnedTypes;
use super::recorded_definitions::RecordedDefinitions;
use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lost_slots::LostSlots;
use crate::ownership::loans::pending::{PendingOperands, PointRange};
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;
use crate::types::Type;

#[derive(Default)]
pub struct LocalValues<'w> {
    regions: ValueRegions,
    replacing: Vec<(BindingId, Holdings)>,
    holding: FxHashMap<BindingId, &'w Type>,
    definitions: RecordedDefinitions,
    lost: FxHashMap<BindingId, LostSlots>,
    pending: PendingOperands,
    captured: FxHashSet<BindingId>,
}

pub struct ResolvedLocals {
    pub regions: ValueRegions,
    pub regions_without_replacements: Option<Box<ValueRegions>>,
    pub unseen_holders: FxHashSet<BindingId>,
    pub definitions: RecordedDefinitions,
    pub lost: FxHashMap<BindingId, LostSlots>,
    pub pending: PendingOperands,
}

impl<'w> LocalValues<'w> {
    pub fn owned(&mut self) -> &mut OwnedLocals {
        self.definitions.locals()
    }

    pub fn define(&mut self, point: PointId, local: DefinedLocal<'w>, held: &Holdings) {
        self.definitions.record(point, local, held);
        self.pending.carry(held, PointRange::new(point, point));
        match local.kind {
            DefinitionKind::Bound => self.regions.flow_into(local.binding, held),
            DefinitionKind::Replaced if held.is_empty() => {}
            DefinitionKind::Replaced => self.replacing.push((local.binding, held.clone())),
        }
        if !held.is_empty() {
            self.holding.insert(local.binding, local.ty);
        }
        let lost = held.lost();
        if !lost.is_empty() {
            self.lost.entry(local.binding).or_default().extend(lost);
        }
    }

    pub fn regions_before_replacements(&self) -> &ValueRegions {
        &self.regions
    }

    pub fn capture(&mut self, captured: BindingId) {
        self.captured.insert(captured);
    }

    pub fn pending(&mut self) -> &mut PendingOperands {
        &mut self.pending
    }

    pub fn resolved(self, types: &OwnedTypes<'_>) -> ResolvedLocals {
        let regions_without_replacements = self.regions_without_replacements();
        let unseen_holders = self.unseen_holders(types);
        let mut regions = self.regions;
        for (binding, held) in &self.replacing {
            regions.flow_into(*binding, held);
        }
        ResolvedLocals {
            regions: regions.resolved(),
            regions_without_replacements,
            unseen_holders,
            definitions: self.definitions,
            lost: self.lost,
            pending: self.pending,
        }
    }

    fn regions_without_replacements(&self) -> Option<Box<ValueRegions>> {
        (!self.replacing.is_empty()).then(|| Box::new(self.regions.clone().resolved()))
    }

    fn unseen_holders(&self, types: &OwnedTypes<'_>) -> FxHashSet<BindingId> {
        if self.holding.is_empty() || self.definitions.replace_no_local() {
            return FxHashSet::default();
        }
        (self.holding.iter())
            .filter(|(_, ty)| !types.drop_plainly(ty))
            .map(|(binding, _)| *binding)
            .chain(self.captured.iter().copied())
            .collect()
    }
}
