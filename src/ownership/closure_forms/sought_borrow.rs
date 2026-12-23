use super::passage::Passage;
use super::reference_layers::ReferenceLayers;
use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SoughtBorrow {
    pub depth: usize,
    pub is_in_a_part: bool,
}

impl SoughtBorrow {
    pub(super) fn outermost() -> Self {
        Self {
            depth: 0,
            is_in_a_part: false,
        }
    }

    pub(super) fn at(self, depth: usize) -> Self {
        Self { depth, ..self }
    }

    pub(super) fn beneath(self, layers: usize) -> Self {
        self.at(ReferenceLayers::beneath(self.depth, layers))
    }

    pub(super) fn in_a_part(self) -> Self {
        Self {
            is_in_a_part: true,
            ..self
        }
    }

    pub(super) fn passed_by(self, passage: Passage) -> Self {
        match passage {
            Passage::Certain => self,
            Passage::Possible => self.in_a_part(),
        }
    }

    pub(super) fn within(self, ty: &Type, layers: ReferenceLayers) -> Option<Self> {
        layers.hold_a_borrow(ty, self.depth).then(|| Self {
            depth: self.depth,
            is_in_a_part: self.is_in_a_part && !layers.hold_one_borrow(ty, self.depth),
        })
    }
}
