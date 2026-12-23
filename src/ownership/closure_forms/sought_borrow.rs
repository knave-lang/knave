use super::reference_layers::ReferenceLayers;
use crate::types::Type;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SoughtBorrow {
    pub depth: usize,
    kept: usize,
    is_in_a_part: bool,
}

impl SoughtBorrow {
    pub(super) fn outermost() -> Self {
        Self {
            depth: 0,
            kept: 1,
            is_in_a_part: false,
        }
    }

    pub(super) fn received_as(ty: &Type, layers: ReferenceLayers) -> Self {
        Self {
            kept: layers.borrows_at(ty, 0),
            ..Self::outermost()
        }
    }

    pub(super) fn at(self, depth: usize) -> Self {
        Self { depth, ..self }
    }

    pub(super) fn beneath(self, layers: usize) -> Self {
        self.at(ReferenceLayers::beneath(self.depth, layers))
    }

    pub(super) fn within(self, ty: &Type, layers: ReferenceLayers) -> Option<Self> {
        let held = layers.borrows_at(ty, self.depth);
        (held > 0).then_some(Self {
            depth: self.depth,
            kept: self.kept.min(held),
            is_in_a_part: held > self.kept,
        })
    }

    pub(super) fn is_short_in_a_cycle(self) -> bool {
        self.is_in_a_part
    }

    pub(super) fn is_short_among(self, sources_are_short: &[bool]) -> bool {
        let mut each = sources_are_short.iter();
        if self.is_in_a_part {
            each.len() > 0 && each.all(|is_short| *is_short)
        } else {
            each.any(|is_short| *is_short)
        }
    }
}
