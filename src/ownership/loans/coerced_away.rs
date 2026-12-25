use super::certainty::Certainty;
use super::depth_set::DepthSet;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct OutermostPossiblyCoercedAway;

impl LayerChange for OutermostPossiblyCoercedAway {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        vec![if layer.depths() == DepthSet::TOP {
            layer & Certainty::Possible
        } else {
            layer
        }]
    }
}
