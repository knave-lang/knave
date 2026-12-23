use super::certainty::Certainty;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub trait LayerChange {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer>;

    fn changed(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let certainty = Certainty::from(layer);
        self.change(layer, shapes)
            .into_iter()
            .map(|changed| changed & certainty)
            .collect()
    }
}
