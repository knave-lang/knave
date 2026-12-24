use super::item_source::ItemSource;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct ReadFromAName;

impl LayerChange for ReadFromAName {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        vec![layer & ItemSource::NamedCollection]
    }
}
