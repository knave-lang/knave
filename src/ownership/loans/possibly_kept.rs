use super::certainty::Certainty;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct PossiblyKept;

impl LayerChange for PossiblyKept {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        vec![layer & Certainty::Possible]
    }
}
