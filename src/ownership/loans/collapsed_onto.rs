use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;

pub struct CollapsedOntoOneReference {
    pub layers: usize,
}

impl LayerChange for CollapsedOntoOneReference {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        (0..self.layers_around_a_reference(layer, shapes))
            .try_fold(layer, |layer, _| layer.shifted(-1))
            .into_iter()
            .collect()
    }
}

impl CollapsedOntoOneReference {
    fn layers_around_a_reference(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> usize {
        let shape = shapes
            .shape_of(layer)
            .and_then(|shape| shape.as_ref().clone().shifted(layer.offset()));
        shape.map_or(self.layers, |shape| {
            self.layers.min(Self::droppable(&shape))
        })
    }

    fn droppable(shape: &LoanShape) -> usize {
        match shape {
            LoanShape::Reference(_, referent) => match referent.as_ref() {
                LoanShape::Contained(_) | LoanShape::Declared(_) => 0,
                LoanShape::Free => usize::MAX,
                LoanShape::Reference(..) => Self::droppable(referent).saturating_add(1),
            },
            LoanShape::Free | LoanShape::Contained(_) | LoanShape::Declared(_) => usize::MAX,
        }
    }
}
