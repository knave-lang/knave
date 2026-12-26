use super::change_id::ChangeId;
use super::layer_placement::LayerPlacement;
use super::loan_layer::LoanLayer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LayerSteps {
    change: Option<ChangeId>,
    placement: LayerPlacement,
}

impl LayerSteps {
    pub const NONE: Self = Self {
        change: None,
        placement: LayerPlacement::UNMOVED,
    };

    pub fn after(change: ChangeId) -> Self {
        Self {
            change: Some(change),
            placement: LayerPlacement::UNMOVED,
        }
    }

    pub fn change(self) -> Option<ChangeId> {
        self.change
    }

    pub fn placement(self) -> LayerPlacement {
        self.placement
    }

    pub fn then_placed(self, placement: LayerPlacement) -> Self {
        Self { placement, ..self }
    }

    pub fn placed(self, layer: LoanLayer) -> Option<LoanLayer> {
        layer.placed(self.placement)
    }
}
