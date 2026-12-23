use crate::ownership::loans::{HeldValue, LoanDepth};

#[derive(Clone, Default)]
pub struct HeldPath(Vec<HeldValue>);

impl HeldPath {
    pub fn through(&self, value: HeldValue) -> Self {
        let mut values = self.0.clone();
        values.push(value);
        Self(values)
    }

    pub fn reaches(&self, layer: LoanDepth) -> bool {
        self.0
            .iter()
            .rev()
            .try_fold(layer, |layer, value| {
                value.steps().placement().placed(layer)
            })
            .is_some()
    }
}
