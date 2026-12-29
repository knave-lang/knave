use crate::ownership::loan_slots::Slot;
use crate::ownership::loans::HeldValue;

#[derive(Clone, Default)]
pub struct HeldPath(Vec<HeldValue>);

impl HeldPath {
    pub fn through(&self, value: HeldValue) -> Self {
        let mut values = self.0.clone();
        values.push(value);
        Self(values)
    }

    pub fn reaches(&self, slot: Slot) -> bool {
        self.0
            .iter()
            .rev()
            .try_fold(slot, |slot, value| value.placement().carry(slot))
            .is_some()
    }
}
