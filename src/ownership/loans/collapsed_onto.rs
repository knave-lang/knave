use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub struct CollapsedOntoOneReference {
    pub references: usize,
}

impl LayerChange for CollapsedOntoOneReference {
    fn change(&self, layer: LoanLayer, _shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        layer.collapsed(self.references).left.into_iter().collect()
    }
}
