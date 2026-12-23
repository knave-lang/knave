use super::depth_set::DepthSet;
use super::loan_depth::LoanDepth;
use super::shape_id::ShapeId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LoanLayer {
    depths: DepthSet,
    shape: Option<ShapedLayer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct ShapedLayer {
    shape: ShapeId,
    offset: isize,
}

impl LoanLayer {
    pub const TOP: Self = Self {
        depths: DepthSet::TOP,
        shape: None,
    };

    pub fn shaped(shape: ShapeId, depths: DepthSet) -> Self {
        Self {
            depths,
            shape: Some(ShapedLayer { shape, offset: 0 }),
        }
    }

    pub fn depths(self) -> DepthSet {
        self.depths
    }

    pub fn shape(self) -> Option<ShapeId> {
        self.shape.map(|shaped| shaped.shape)
    }

    pub fn offset(self) -> isize {
        self.shape.map_or(0, |shaped| shaped.offset)
    }

    pub fn without_shape(self) -> Self {
        Self {
            shape: None,
            ..self
        }
    }

    pub fn shifted(self, offset: isize) -> Option<Self> {
        let depths = self.depths.shifted(offset);
        let shape = self
            .shape
            .map(|shaped| ShapedLayer {
                offset: shaped.offset + offset,
                ..shaped
            })
            .filter(|shaped| shaped.offset.unsigned_abs() < LoanDepth::LAYERS);
        (!depths.is_empty()).then_some(Self { depths, shape })
    }
}

impl From<LoanDepth> for LoanLayer {
    fn from(depth: LoanDepth) -> Self {
        Self::from(DepthSet::from(depth))
    }
}

impl From<DepthSet> for LoanLayer {
    fn from(depths: DepthSet) -> Self {
        Self {
            depths,
            shape: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LoanLayer;
    use crate::ownership::loans::depth_set::DepthSet;
    use crate::ownership::loans::loan_depth::LoanDepth;
    use crate::ownership::loans::shape_id::ShapeId;

    #[test]
    fn a_layer_shifted_above_the_top_is_gone() {
        assert_eq!(LoanLayer::TOP.shifted(-1), None);
        assert_eq!(
            LoanLayer::TOP.shifted(1),
            Some(LoanLayer::from(LoanDepth::at(1)))
        );
    }

    #[test]
    fn a_layer_shifted_past_every_layer_loses_its_shape() {
        let every_depth = DepthSet::at_or_beneath(LoanDepth::TOP);
        let shaped = LoanLayer::shaped(ShapeId::at(0), every_depth);
        assert_eq!(shaped.shifted(3).map(LoanLayer::offset), Some(3));
        let past = shaped.shifted(16);
        assert_eq!(past, Some(LoanLayer::from(LoanDepth::DEEPEST)));
    }
}
