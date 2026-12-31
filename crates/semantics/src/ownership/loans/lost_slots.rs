use super::sorted_set::SortedSet;
use crate::ownership::loan_slots::{Slot, SlotLinks};

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct LostSlots {
    slots: SortedSet<Slot>,
}

impl LostSlots {
    pub fn everywhere() -> Self {
        Self {
            slots: [Slot::ANYWHERE].into_iter().collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn include(&self, other: &Self) -> bool {
        other.slots.iter().all(|slot| self.slots.contains(&slot))
    }

    pub fn moved(&self, links: &SlotLinks) -> Self {
        Self {
            slots: (self.slots.iter())
                .flat_map(|slot| links.carry(slot))
                .collect(),
        }
    }

    pub fn extend(&mut self, other: &Self) {
        self.slots.extend(other.slots.iter());
    }
}
