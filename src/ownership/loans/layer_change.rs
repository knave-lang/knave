use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub trait LayerChange {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer>;
}
