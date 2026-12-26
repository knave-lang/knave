use super::item_source::ItemSource;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct ItemsFrom {
    pub source: ItemSource,
}

impl LayerChange for ItemsFrom {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        vec![layer & self.source]
    }
}
