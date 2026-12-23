use std::mem;

use super::holdings::Holdings;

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

    pub fn lend(&mut self, lent: Holdings) {
        self.lent = mem::take(&mut self.lent).merged(lent);
    }

    pub fn holds_nothing(&self) -> bool {
        self.held == Holdings::default()
    }

    pub fn beneath(&self) -> Holdings {
        self.held.referent()
    }

    pub fn all(&self) -> Holdings {
        self.held.clone().merged(self.lent.clone())
    }

    pub fn into_all(self) -> Holdings {
        self.held.merged(self.lent)
    }
}
