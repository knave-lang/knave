use super::layer_marks::LayerMarks;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;

pub trait LayerChange {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer>;

    fn changed(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let marks = LayerMarks::from(layer);
        self.change(layer, shapes)
            .into_iter()
            .map(|changed| changed & marks)
            .filter(|changed| LayerMarks::from(*changed).place_the_loan())
            .collect()
    }
}
