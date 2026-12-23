use super::declared_parts::DeclaredPart;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;

pub struct ReadFrom<'w> {
    pub part: DeclaredPart<'w>,
}

impl LayerChange for ReadFrom<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        let Some(shape) = shapes.shape_of(layer) else {
            return vec![layer];
        };
        let Some(read) = self.read_out_of(&shape, shapes) else {
            return vec![layer];
        };
        let offset = layer.offset();
        shapes
            .layer_of(read)
            .and_then(|read| read.shifted(offset))
            .into_iter()
            .collect()
    }
}

impl ReadFrom<'_> {
    fn read_out_of(&self, shape: &LoanShape, shapes: &LoanShapes<'_>) -> Option<LoanShape> {
        match shape {
            LoanShape::Free => None,
            LoanShape::Reference(loan, referent) => {
                let read = self.read_out_of(referent, shapes)?;
                Some(LoanShape::reference(*loan, read))
            }
            LoanShape::Declared(declared) if declared.owner == self.part.owner => {
                Some(shapes.of_part(self.part, declared))
            }
            LoanShape::Declared(declared) => self.read_out_of_each(&declared.arguments, shapes),
            LoanShape::Contained(parts) => self.read_out_of_each(parts, shapes),
        }
    }

    fn read_out_of_each(&self, parts: &[LoanShape], shapes: &LoanShapes<'_>) -> Option<LoanShape> {
        let read: Vec<LoanShape> = parts
            .iter()
            .filter_map(|part| self.read_out_of(part, shapes))
            .collect();
        (!read.is_empty()).then(|| LoanShape::contained(read))
    }
}
