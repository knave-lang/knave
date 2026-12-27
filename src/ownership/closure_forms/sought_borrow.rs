use super::borrow_depth::BorrowDepth;
use super::borrow_layers::BorrowLayers;
use super::passage::Passage;
use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SoughtBorrow {
    depth: BorrowDepth,
    is_in_a_part: bool,
}

impl SoughtBorrow {
    pub(super) const OUTERMOST: Self = Self {
        depth: BorrowDepth::OUTERMOST,
        is_in_a_part: false,
    };

    pub(super) fn depth(self) -> BorrowDepth {
        self.depth
    }

    pub(super) fn is_in_a_part(self) -> bool {
        self.is_in_a_part
    }

    pub(super) fn inside_one_layer(self) -> Self {
        self.passed_at(self.depth.inside(1), Passage::Certain)
    }

    pub(super) fn beneath(self, layers: usize) -> Self {
        self.passed_at(self.depth.beneath(layers), Passage::Certain)
    }

    pub(super) fn passed_at(self, depth: BorrowDepth, passage: Passage) -> Self {
        Self {
            depth,
            is_in_a_part: self.is_in_a_part || passage != Passage::Certain,
        }
    }

    pub(super) fn whole(self) -> Self {
        Self {
            is_in_a_part: false,
            ..self
        }
    }

    pub(super) fn within(self, ty: &Type, layers: BorrowLayers) -> Option<Self> {
        layers.hold_a_borrow(ty, self.depth).then(|| Self {
            is_in_a_part: self.is_in_a_part && !layers.hold_one_borrow(ty, self.depth),
            ..self
        })
    }
}
