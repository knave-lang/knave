use std::borrow::Cow;

use super::holdings::Holdings;
use crate::ownership::loan_slots::SlotMove;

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

    pub fn is_empty(&self) -> bool {
        self.held.is_empty() && self.lent.is_empty()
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
