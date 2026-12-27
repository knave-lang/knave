use std::borrow::Cow;

use super::holdings::Holdings;
use crate::ownership::loan_slots::{SlotLinks, SlotMove};

pub struct PassedHoldings {
    held: Holdings,
    lent: Holdings,
}

impl PassedHoldings {
    pub fn kept(held: Holdings) -> Self {
        Self {
            held,
            lent: Holdings::default(),
        }
    }

    pub fn lending(self, lent: Holdings) -> Self {
        Self { lent, ..self }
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

    pub fn beneath(self) -> Holdings {
        self.held.moved(&SlotMove::BENEATH_THE_TOP.into())
    }

    pub fn all(self) -> Holdings {
        self.held.merged(self.lent)
    }

    pub fn received(&self) -> Cow<'_, Holdings> {
        if self.lent.is_empty() {
            Cow::Borrowed(&self.held)
        } else {
            Cow::Owned(self.held.clone().merged(self.lent.clone()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Holdings, PassedHoldings};
    use crate::ownership::loans::lost_slots::LostSlots;

    #[test]
    fn a_borrow_lost_in_the_value_or_in_its_loan_is_held() {
        let lost = || Holdings::from(LostSlots::everywhere());
        let kept = PassedHoldings::kept;
        assert!(kept(lost()).hold_a_lost_borrow());
        assert!(
            kept(Holdings::default())
                .lending(lost())
                .hold_a_lost_borrow()
        );
        assert!(!kept(Holdings::default()).hold_a_lost_borrow());
    }
}
