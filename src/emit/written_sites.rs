use rustc_hash::FxHashSet;

use super::function_slot::FunctionSlot;
use super::slot_entry::TypeReach;
use super::written_value::WrittenValue;
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct WrittenSites {
    lets: FxHashSet<BindingId>,
    values: FxHashSet<WrittenValue>,
}

impl WrittenSites {
    pub(super) fn count(&self) -> usize {
        self.lets.len() + self.values.len()
    }

    pub(super) fn is_empty(&self) -> bool {
        self.count() == 0
    }

    pub(super) fn extend(&mut self, other: Self) {
        self.lets.extend(other.lets);
        self.values.extend(other.values);
    }

    pub(super) fn add_lets(&mut self, lets: impl IntoIterator<Item = BindingId>) {
        self.lets.extend(lets);
    }

    pub(super) fn add_value(&mut self, value: Option<WrittenValue>) {
        self.values.extend(value);
    }

    pub(super) fn has_let(&self, local: BindingId) -> bool {
        self.lets.contains(&local)
    }

    pub(super) fn has_value(&self, value: &WrittenValue) -> bool {
        self.values.contains(value)
    }

    pub(super) fn types_slot(&self, slot: &FunctionSlot) -> bool {
        (slot.empty_lets.iter()).any(|local| self.has_let(*local))
    }

    pub(super) fn types_reach(&self, reach: TypeReach) -> bool {
        match reach {
            TypeReach::Let(local) => self.has_let(local),
            TypeReach::Written => true,
            TypeReach::Open | TypeReach::AfterSibling => false,
        }
    }
}
