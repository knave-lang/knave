use super::found_borrow::FoundBorrow;
use super::judgement::Judgement;
use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;

pub(super) struct ShortnessDecision {
    found: Vec<FoundBorrow>,
}

impl ShortnessDecision {
    pub(super) fn among(found: impl IntoIterator<Item = FoundBorrow>) -> Self {
        Self {
            found: found.into_iter().collect(),
        }
    }

    pub(super) fn judgement(&self, sought: SoughtBorrow) -> Judgement {
        Judgement {
            is_short: self.is_short(sought),
            lends_only_short: self.all_are(|judgement| judgement.lends_only_short),
        }
    }

    fn is_short(&self, sought: SoughtBorrow) -> bool {
        let mut certain = (self.found.iter())
            .filter(|borrow| borrow.passage != Passage::Possible)
            .peekable();
        if sought.is_in_a_part() || certain.peek().is_none() {
            self.all_are(|judgement| judgement.is_short)
        } else {
            certain.any(|borrow| borrow.judgement.is_short)
        }
    }

    fn all_are(&self, short: impl Fn(Judgement) -> bool) -> bool {
        !self.found.is_empty() && self.found.iter().all(|borrow| short(borrow.judgement))
    }
}
