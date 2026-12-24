use super::found_borrow::FoundBorrow;
use super::judgement::Judgement;
use super::shortness_decision::ShortnessDecision;
use super::sought_borrow::SoughtBorrow;
use crate::types::TypedLambda;

#[derive(Clone, Copy)]
pub(super) enum BorrowQuestion<'e> {
    IsShort,
    MayBeShort,
    MayBeAShortResultOf(&'e TypedLambda),
}

impl BorrowQuestion<'_> {
    pub(super) fn about(self, known: Judgement) -> Judgement {
        match self {
            Self::IsShort | Self::MayBeShort => known,
            Self::MayBeAShortResultOf(_) => false.into(),
        }
    }

    pub(super) fn among(
        self,
        found: impl IntoIterator<Item = FoundBorrow>,
        sought: SoughtBorrow,
    ) -> Judgement {
        match self {
            Self::IsShort => ShortnessDecision::among(found).judgement(sought),
            Self::MayBeShort | Self::MayBeAShortResultOf(_) => Judgement {
                is_short: found.into_iter().any(|borrow| borrow.judgement.is_short),
                lends_only_short: false,
            },
        }
    }

    pub(super) fn presumes_short(self, repeated: SoughtBorrow) -> bool {
        matches!(self, Self::IsShort) && repeated.is_in_a_part()
    }
}
