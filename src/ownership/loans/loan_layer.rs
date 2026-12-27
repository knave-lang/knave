use std::ops::BitAnd;

use super::depth_set::DepthSet;
use super::layer_marks::LayerMarks;
use super::layer_placement::LayerPlacement;
use super::loan_depth::LoanDepth;
use super::shape_id::ShapeId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoanLayer {
    depths: DepthSet,
    shape: Option<ShapedLayer>,
    absent_references: u8,
    marks: LayerMarks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapedLayer {
    shape: ShapeId,
    offset: i8,
}

pub struct CollapsedLayer {
    pub left: Option<LoanLayer>,
    pub is_dropped_in_part: bool,
}

impl ShapedLayer {
    pub fn shape(self) -> ShapeId {
        self.shape
    }

    pub fn offset(self) -> isize {
        isize::from(self.offset)
    }

    fn shifted(self, offset: isize) -> Option<Self> {
        let shifted = self.offset() + offset;
        let offset = i8::try_from(shifted).ok()?;
        (shifted.unsigned_abs() < LoanDepth::LAYERS).then_some(Self { offset, ..self })
    }
}

impl LoanLayer {
    pub const TOP: Self = Self {
        depths: DepthSet::TOP,
        shape: None,
        absent_references: 0,
        marks: LayerMarks::NONE,
    };

    pub fn shaped(shape: ShapeId, depths: DepthSet) -> Self {
        Self {
            depths,
            shape: Some(ShapedLayer { shape, offset: 0 }),
            ..Self::TOP
        }
    }

    pub fn depths(self) -> DepthSet {
        self.depths
    }

    pub fn shape(self) -> Option<ShapedLayer> {
        self.shape
    }

    pub fn of_a_value_without(self, absent_references: usize) -> Self {
        Self {
            absent_references: u8::try_from(absent_references).unwrap_or(u8::MAX),
            ..self
        }
    }

    pub fn collapsed(self, references: usize) -> CollapsedLayer {
        let present = references.saturating_sub(usize::from(self.absent_references));
        CollapsedLayer {
            left: (0..present).try_fold(self.of_a_value_without(0), |layer, _| layer.shifted(-1)),
            is_dropped_in_part: (self.depths.depths()).any(|depth| depth.index() < present),
        }
    }

    pub fn placed(self, placement: LayerPlacement) -> Option<Self> {
        let depths = self
            .depths
            .depths()
            .filter(|depth| placement.keeps(*depth))
            .map(DepthSet::from)
            .fold(DepthSet::default(), DepthSet::union);
        Self { depths, ..self }.shifted(placement.offset())
    }

    pub fn shifted(self, offset: isize) -> Option<Self> {
        let depths = self.depths.shifted(offset);
        let shape = self.shape.and_then(|shaped| shaped.shifted(offset));
        (!depths.is_empty()).then_some(Self {
            depths,
            shape,
            ..self
        })
    }
}

impl<M: Into<LayerMarks>> BitAnd<M> for LoanLayer {
    type Output = Self;

    fn bitand(self, marks: M) -> Self {
        Self {
            marks: self.marks & marks.into(),
            ..self
        }
    }
}

impl From<LoanLayer> for LayerMarks {
    fn from(layer: LoanLayer) -> Self {
        layer.marks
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
            ..Self::TOP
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
    fn a_collapse_drops_only_the_references_that_the_value_has() {
        let second = LoanLayer::from(LoanDepth::at(1));
        assert_eq!(second.collapsed(1).left, Some(LoanLayer::TOP));
        assert_eq!(second.collapsed(2).left, None);
        let without_one = second.of_a_value_without(1);
        assert_eq!(without_one.collapsed(2).left, Some(LoanLayer::TOP));
        assert_eq!(without_one.collapsed(1).left, Some(second));
    }

    #[test]
    fn a_layer_shifted_past_every_layer_loses_its_shape() {
        let every_depth = DepthSet::at_or_beneath(LoanDepth::TOP);
        let shaped = LoanLayer::shaped(ShapeId::at(0), every_depth);
        assert_eq!(
            shaped
                .shifted(3)
                .and_then(LoanLayer::shape)
                .map(|kept| kept.offset()),
            Some(3)
        );
        let past = shaped.shifted(16);
        assert_eq!(past, Some(LoanLayer::from(LoanDepth::DEEPEST)));
    }
}
