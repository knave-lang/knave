use super::lifted_lets::LiftedLets;
use super::text_references::TextReferences;
use crate::ownership::loan_slots::{CoercedReferences, WantedSlots};
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub(super) enum Passed {
    ByCoercion(CoercedReferences),
    ToText,
    ToALet,
}

impl Passed {
    pub(super) const AS_IT_IS: Self = Self::ByCoercion(CoercedReferences::NONE);

    pub(super) fn wanted(self) -> WantedSlots {
        match self {
            Self::ByCoercion(references) => references.behind(&WantedSlots::all()),
            Self::ToText | Self::ToALet => WantedSlots::all(),
        }
    }

    pub(super) fn text_references(self) -> TextReferences {
        match self {
            Self::ToText => TextReferences::CoercedOutOfAHolder,
            Self::ByCoercion(_) | Self::ToALet => TextReferences::Kept,
        }
    }

    pub(super) fn lifted_lets_of(self, block: &TypedExpr) -> LiftedLets {
        match self {
            Self::ByCoercion(_) | Self::ToText => LiftedLets::default(),
            Self::ToALet => LiftedLets::of(block),
        }
    }
}
