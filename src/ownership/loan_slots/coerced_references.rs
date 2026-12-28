use super::slot_links::SlotLinks;
use super::slot_move::SlotMove;
use super::wanted_slots::WantedSlots;
use crate::types::{Type, TypedExpr};

#[derive(Clone, Copy)]
pub struct CoercedReferences(usize);

impl CoercedReferences {
    pub const NONE: Self = Self(0);

    pub fn between(value: &Type, read_as: &Type) -> Self {
        Self(
            (value.depth_of_references_and_muts())
                .saturating_sub(read_as.depth_of_references_and_muts()),
        )
    }

    pub fn read_through(reference: &TypedExpr, value: &TypedExpr) -> Self {
        Self(Self::between(&reference.ty, &value.ty).0.max(1))
    }

    pub fn behind(self, wanted: &WantedSlots) -> WantedSlots {
        let read = SlotLinks::from(SlotMove::TO_THE_REFERENT);
        (0..self.0).fold(wanted.clone(), |wanted, _| wanted.reaching(&read))
    }
}

impl From<usize> for CoercedReferences {
    fn from(references: usize) -> Self {
        Self(references)
    }
}
