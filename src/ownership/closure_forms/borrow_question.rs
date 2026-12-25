use std::ptr;

use super::ending_block::EndingBlock;
use super::found_borrow::FoundBorrow;
use super::judgement::Judgement;
use super::shortness_decision::ShortnessDecision;
use super::sought_borrow::SoughtBorrow;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Clone, Copy)]
pub(super) enum BorrowQuestion<'e> {
    IsShort,
    MayBeShort,
    MayBeAShortResultOf(&'e TypedLambda),
    MayBeATemporaryOf(EndingBlock<'e>),
    MayBeATemporaryThrough(&'e TypedLambda, EndingBlock<'e>),
    MayComeOutOf(EndingBlock<'e>),
}

impl<'q> BorrowQuestion<'q> {
    pub(super) fn about(self, known: Judgement) -> Judgement {
        match self {
            Self::IsShort | Self::MayBeShort => known,
            _ => false.into(),
        }
    }

    pub(super) fn about_a_temporary(self, known: Judgement) -> Judgement {
        match self {
            Self::MayBeATemporaryOf(block) if block.ends_temporaries() => known,
            _ => self.about(known),
        }
    }

    pub(super) fn about_a_local(self, local: BindingId) -> Judgement {
        match self {
            Self::MayBeATemporaryOf(block) => block.ends(local).into(),
            _ => self.about(true.into()),
        }
    }

    pub(super) fn ending_block(self) -> Option<EndingBlock<'q>> {
        match self {
            Self::MayBeATemporaryOf(block) | Self::MayBeATemporaryThrough(_, block) => Some(block),
            _ => None,
        }
    }

    pub(super) fn is_answered_by(self, value: &TypedExpr) -> bool {
        match self {
            Self::MayComeOutOf(block) => {
                (block.result()).is_some_and(|result| ptr::eq(result, value))
            }
            _ => false,
        }
    }

    pub(super) fn of_what_is_lent_to(self, called: &TypedLambda) -> Option<Self> {
        match self {
            Self::MayBeAShortResultOf(closure) if ptr::eq(closure, called) => {
                Some(Self::MayBeShort)
            }
            Self::MayBeATemporaryThrough(closure, block) if ptr::eq(closure, called) => {
                Some(Self::MayBeATemporaryOf(block))
            }
            _ => None,
        }
    }

    pub(super) fn among(
        self,
        found: impl IntoIterator<Item = FoundBorrow>,
        sought: SoughtBorrow,
    ) -> Judgement {
        match self {
            Self::IsShort => ShortnessDecision::among(found).judgement(sought),
            _ => Judgement {
                is_short: found.into_iter().any(|borrow| borrow.judgement.is_short),
                lends_only_short: false,
            },
        }
    }
}
