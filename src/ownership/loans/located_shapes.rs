use super::loan_depth::LoanDepth;
use super::loan_layer::LoanLayer;
use super::loan_shape::LoanShape;
use super::loan_shapes::LoanShapes;
use super::reference_loan::ReferenceLoan;
use crate::types::Type;

pub struct LocatedShapes<'s, 'p> {
    shapes: &'s LoanShapes<'p>,
}

impl<'s, 'p> LocatedShapes<'s, 'p> {
    pub fn new(shapes: &'s LoanShapes<'p>) -> Self {
        Self { shapes }
    }

    pub fn of(&self, layer: LoanLayer, ty: &Type) -> Option<Vec<LoanShape>> {
        if let Some(shape) = self.shapes.shape_of(layer) {
            let offset = layer.shape().map_or(0, |shaped| shaped.offset());
            return Some(vec![shape.as_ref().clone().shifted(offset)?]);
        }
        layer
            .depths()
            .depths()
            .map(|depth| self.lent_at(depth, ty))
            .collect()
    }

    fn lent_at(&self, depth: LoanDepth, ty: &Type) -> Option<LoanShape> {
        match ty {
            Type::Ref(..) | Type::Mut(..) if depth == LoanDepth::TOP => {
                Some(LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free))
            }
            Type::Ref(_, inner) | Type::Mut(_, inner) => {
                let referent = self.lent_at(depth.shifted(-1)?, inner)?;
                Some(LoanShape::reference(ReferenceLoan::Free, referent))
            }
            Type::Named(named, arguments)
                if self.shapes.parts().type_parameters(*named).is_none() =>
            {
                let parts: Vec<Option<LoanShape>> = arguments
                    .iter()
                    .map(|argument| self.lent_at(depth, argument))
                    .collect();
                parts.iter().any(Option::is_some).then(|| {
                    LoanShape::contained(
                        parts
                            .into_iter()
                            .map(|part| part.unwrap_or(LoanShape::Free))
                            .collect(),
                    )
                })
            }
            _ => None,
        }
    }
}
