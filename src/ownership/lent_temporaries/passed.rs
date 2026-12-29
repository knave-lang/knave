use super::lifted_lets::LiftedLets;
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::TypedExpr;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Passed {
    ByCoercion(CoercedReferences),
    ToALet,
}

impl Passed {
    pub(super) const AS_IT_IS: Self = Self::ByCoercion(CoercedReferences::NONE);

    pub(super) fn wanted(self) -> WantedSlots {
        match self {
            Self::ByCoercion(references) => references.behind(&WantedSlots::all()),
            Self::ToALet => WantedSlots::all(),
        }
    }

    pub(super) fn lifted_lets_of(self, block: &TypedExpr) -> LiftedLets {
        match self {
            Self::ByCoercion(_) => LiftedLets::default(),
            Self::ToALet => LiftedLets::of(block),
        }
    }
}
