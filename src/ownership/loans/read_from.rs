use super::declared_parts::DeclaredPart;
use super::layer_change::LayerChange;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;

pub struct ReadFrom<'w> {
    pub part: DeclaredPart<'w>,
    pub absent_references: usize,
}

impl<'w> ReadFrom<'w> {
    pub fn value(part: DeclaredPart<'w>) -> Self {
        Self {
            part,
            absent_references: 0,
        }
    }
}

impl LayerChange for ReadFrom<'_> {
    fn change(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Vec<LoanLayer> {
        self.read(layer, shapes)
            .map(|read| read.of_a_value_without(self.absent_references))
            .into_iter()
            .collect()
    }
}

impl ReadFrom<'_> {
    fn read(&self, layer: LoanLayer, shapes: &LoanShapes<'_>) -> Option<LoanLayer> {
        let read = shapes
            .shape_of(layer)
            .and_then(|shape| self.read_out_of(&shape, shapes));
        match read {
            Some(read) => {
                let offset = layer.shape().map_or(0, |shaped| shaped.offset());
                shapes.layer_of(read)?.shifted(offset)
            }
            None => Some(layer),
        }
    }

    fn read_out_of(&self, shape: &LoanShape, shapes: &LoanShapes<'_>) -> Option<LoanShape> {
        match shape {
            LoanShape::Reference(loan, referent) => {
                let read = self.read_out_of(referent, shapes)?;
                Some(LoanShape::reference(*loan, read))
            }
            LoanShape::Declared(declared) if declared.owner == self.part.owner => {
                Some(shapes.of_part(self.part, declared))
            }
            LoanShape::Free | LoanShape::Declared(_) => None,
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
