use std::borrow::Cow;

use super::holdings::Holdings;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};
use crate::types::PositionTie;

#[derive(Clone)]
pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
}

impl PassedHoldings {
    pub fn new(held: Holdings, lent: Holdings) -> Self {
        Self { held, lent }
    }

    pub fn moved(self, links: &SlotLinks) -> Self {
        Self {
            held: self.held.moved(links),
            lent: self.lent.moved(links),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty() && self.lent.is_empty()
    }

    pub fn hold_a_lost_borrow(&self) -> bool {
        !(self.held.lost().is_empty() && self.lent.lost().is_empty())
    }

    pub fn tied_by(self, tie: PositionTie) -> Holdings {
        match tie {
            PositionTie::HeldBeneath => self.held.moved(&SlotMove::BENEATH_THE_TOP.into()),
            PositionTie::LentOutermost => self.all().moved(&SlotMove::TOP_ONLY.into()),
            PositionTie::Lent | PositionTie::Held => self.all(),
        }
    }

    pub fn all(self) -> Holdings {
        self.held.merged(self.lent)
    }

    pub fn received(&self) -> Cow<'_, Holdings> {
        if self.lent.is_empty() {
            Cow::Borrowed(&self.held)
        } else if self.held.is_empty() {
            Cow::Borrowed(&self.lent)
        } else {
            Cow::Owned(self.held.clone().merged(self.lent.clone()))
        }
    }
}

impl From<&[PassedHoldings]> for Holdings {
    fn from(passed: &[PassedHoldings]) -> Self {
        (passed.iter())
            .map(|passed| passed.received().into_owned())
            .fold(Self::default(), Self::merged)
    }
}

#[cfg(test)]
mod tests {
    use super::{Holdings, PassedHoldings};
    use crate::ownership::loans::lost_slots::LostSlots;

    #[test]
    fn a_borrow_lost_in_the_value_or_in_its_loan_is_held() {
        let lost = || Holdings::from(LostSlots::everywhere());
        let nothing = Holdings::default;
        assert!(PassedHoldings::new(lost(), nothing()).hold_a_lost_borrow());
        assert!(PassedHoldings::new(nothing(), lost()).hold_a_lost_borrow());
        assert!(!PassedHoldings::new(nothing(), nothing()).hold_a_lost_borrow());
    }
}
