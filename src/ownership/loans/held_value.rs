use super::kept_captures::KeptCaptures;
use crate::core::BindingId;
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum HeldRole {
    Value,
    CallResult,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldValue {
    binding: BindingId,
    role: HeldRole,
    placement: SlotMove,
    kept_captures: KeptCaptures,
}

impl HeldRole {
    pub fn of(self, binding: BindingId) -> HeldValue {
        HeldValue {
            binding,
            role: self,
            placement: SlotMove::STAY,
            kept_captures: KeptCaptures::All,
        }
    }
}

impl From<HeldValue> for SlotMove {
    fn from(value: HeldValue) -> Self {
        value.placement
    }
}

impl From<HeldValue> for SlotLinks {
    fn from(value: HeldValue) -> Self {
        value.placement.into()
    }
}

impl HeldValue {
    pub fn of(binding: BindingId) -> Self {
        HeldRole::Value.of(binding)
    }

    pub fn role(&self) -> HeldRole {
        self.role
    }

    pub fn binding(&self) -> BindingId {
        self.binding
    }

    pub fn kept_captures(&self) -> KeptCaptures {
        self.kept_captures
    }

    pub fn narrowed(self, kept: KeptCaptures) -> Self {
        Self {
            kept_captures: self.kept_captures.narrowed(kept),
            ..self
        }
    }

    pub fn moved(self, link: SlotMove) -> Option<Self> {
        Some(Self {
            placement: self.placement.then(link)?,
            ..self
        })
    }

    pub fn placed(&self, slot: Slot) -> Option<Slot> {
        self.placement.carry(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::HeldValue;
    use crate::core::BindingId;
    use crate::ownership::loan_slots::{Slot, SlotMove, SlotPath};

    #[test]
    fn a_moved_value_places_each_slot_where_its_moves_carry_it() {
        let value = HeldValue::of(BindingId::from_index(1));
        let within = Slot::exact(SlotPath::REFERENT);
        let held = value.moved(SlotMove::INTO_A_REFERENCE);
        let read = value.moved(SlotMove::TO_THE_REFERENT);
        assert_eq!(held.and_then(|held| held.placed(Slot::TOP)), Some(within));
        assert_eq!(read.and_then(|read| read.placed(within)), Some(Slot::TOP));
        assert_eq!(read.and_then(|read| read.placed(Slot::TOP)), None);
    }
}
