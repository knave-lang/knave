use super::change_id::ChangeId;
use super::loan_layer::LoanLayer;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct LayerSteps {
    change: Option<ChangeId>,
    offset: isize,
}

impl LayerSteps {
    pub fn after(change: ChangeId) -> Self {
        Self {
            change: Some(change),
            offset: 0,
        }
    }

    pub fn change(self) -> Option<ChangeId> {
        self.change
    }

    pub fn then_shifted(self, offset: isize) -> Self {
        Self {
            offset: self.offset + offset,
            ..self
        }
    }

    pub fn shifted(self, layer: LoanLayer) -> Option<LoanLayer> {
        layer.shifted(self.offset)
    }
}
