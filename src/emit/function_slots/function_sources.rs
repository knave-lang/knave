use rustc_hash::FxHashSet;

use super::function_slot::FunctionSlot;
use super::slot_arena::SlotArena;
use super::slot_entry::{SlotEntry, SlotSource, TypeReach};
use super::written_sites::WrittenSites;
use crate::core::BindingId;
use crate::types::TypeVar;

pub(super) struct FunctionSources<'s> {
    slots: &'s SlotArena,
    visited: FxHashSet<TypeVar>,
}

impl<'s> FunctionSources<'s> {
    pub(super) fn new(slots: &'s SlotArena) -> Self {
        Self {
            slots,
            visited: FxHashSet::default(),
        }
    }

    pub(super) fn sites_of(&mut self, entry: &SlotEntry) -> WrittenSites {
        let mut sites = WrittenSites::default();
        match (entry.reach, entry.source) {
            (TypeReach::Let(local), _) => sites.add_lets([local]),
            (TypeReach::Open | TypeReach::OpaqueResult, SlotSource::Slot(value)) => {
                sites.extend(self.sites_behind(value));
                if sites.is_empty() {
                    sites.add_value(self.slots.get(value).written_at.clone());
                }
            }
            _ => {}
        }
        sites
    }

    fn sites_behind(&mut self, value: TypeVar) -> WrittenSites {
        let mut sites = WrittenSites::default();
        if self.visited.insert(self.slots.find(value)) {
            let slot = self.slots.get(value);
            sites.add_lets(slot.empty_lets.iter().map(|empty| empty.local));
            for entry in Self::typed_entries(slot) {
                sites.extend(self.sites_of(entry));
            }
        }
        sites
    }

    pub(super) fn sites_of_the_closure(&mut self, entry: &SlotEntry) -> WrittenSites {
        let SlotSource::Slot(value) = entry.source else {
            return WrittenSites::default();
        };
        let behind = self.closure_sites_behind(value);
        if behind.is_empty() {
            self.site_at(entry.reach, value)
        } else {
            behind
        }
    }

    fn closure_sites_behind(&mut self, value: TypeVar) -> WrittenSites {
        let mut sites = WrittenSites::default();
        if self.visited.insert(self.slots.find(value)) {
            for entry in &self.slots.get(value).entries {
                sites.extend(self.sites_of_the_closure(entry));
            }
        }
        sites
    }

    fn site_at(&self, reach: TypeReach, value: TypeVar) -> WrittenSites {
        let mut sites = WrittenSites::default();
        match reach {
            TypeReach::Let(local) => sites.add_lets([local]),
            TypeReach::Open | TypeReach::OpaqueResult | TypeReach::Assigned => {
                sites.add_value(self.slots.get(value).written_at.clone());
            }
            TypeReach::AfterSibling | TypeReach::Written => {}
        }
        sites
    }

    pub(super) fn locals_behind(&mut self, value: TypeVar) -> Vec<BindingId> {
        if !self.visited.insert(self.slots.find(value)) {
            return Vec::new();
        }
        (self.slots.get(value).entries.iter())
            .flat_map(|entry| self.locals_through(entry))
            .collect()
    }

    fn locals_through(&mut self, entry: &SlotEntry) -> Vec<BindingId> {
        let mut locals = match entry.source {
            SlotSource::Slot(value) => self.locals_behind(value),
            SlotSource::Known(_) => Vec::new(),
        };
        if let (TypeReach::Let(local), []) = (entry.reach, locals.as_slice()) {
            locals.push(local);
        }
        locals
    }

    pub(super) fn are_called_behind(&mut self, value: TypeVar) -> bool {
        if !self.visited.insert(self.slots.find(value)) {
            return false;
        }
        let slot = self.slots.get(value);
        slot.is_called
            || (slot.entries.iter()).any(|entry| match entry.source {
                SlotSource::Slot(value) => self.are_called_behind(value),
                SlotSource::Known(_) => false,
            })
    }

    fn typed_entries(slot: &FunctionSlot) -> &[SlotEntry] {
        if slot.takes_any {
            slot.entries.get(..1).unwrap_or_default()
        } else {
            &slot.entries
        }
    }
}
