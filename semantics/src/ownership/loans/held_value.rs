use super::kept_captures::KeptCaptures;
use crate::core::BindingId;
use crate::ownership::loan_slots::SlotMove;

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

    pub fn placement(&self) -> SlotMove {
        self.placement
    }
}

#[cfg(test)]
mod tests {
    use super::HeldValue;
    use crate::core::BindingId;
    use crate::ownership::loan_slots::{Slot, SlotMove};

    #[test]
    fn a_moved_value_places_each_slot_where_its_moves_carry_it() {
        let value = HeldValue::of(BindingId::from_index(1));
        let within = Slot::REFERENT;
        let held = value.moved(SlotMove::INTO_A_REFERENCE);
        let read = value.moved(SlotMove::TO_THE_REFERENT);
        assert_eq!(
            held.and_then(|held| held.placement().carry(Slot::TOP)),
            Some(within)
        );
        assert_eq!(
            read.and_then(|read| read.placement().carry(within)),
            Some(Slot::TOP)
        );
        assert_eq!(
            read.and_then(|read| read.placement().carry(Slot::TOP)),
            None
        );
    }
}
