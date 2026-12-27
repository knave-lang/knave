use super::declared_part::DeclaredPart;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shapes::LoanShapes;
use super::read_from::ReadFrom;

pub struct LeftByUpdate<'w> {
    parts: Vec<DeclaredPart<'w>>,
}

impl<'w> LeftByUpdate<'w> {
    pub fn of(parts: Vec<DeclaredPart<'w>>) -> Self {
        Self { parts }
    }
}

impl LayerChange for LeftByUpdate<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let may_lie_on =
            |part: &DeclaredPart<'_>| !ReadFrom::value(*part).change(layer, shapes).is_empty();
        if self.parts.iter().any(may_lie_on) {
            vec![layer]
        } else {
            Vec::new()
        }
    }
}
