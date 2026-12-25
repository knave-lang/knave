use std::borrow::Cow;
use std::mem;

use super::argument_move::ArgumentMove;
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

    pub fn lend(&mut self, lent: Holdings) {
        self.lent = mem::take(&mut self.lent).merged(lent);
    }

    pub fn keep(&mut self, kept: impl Fn(Holdings) -> Holdings) {
        for held in [&mut self.held, &mut self.lent] {
            if *held != Holdings::default() {
                *held = kept(mem::take(held));
            }
        }
    }

    pub fn moved(self, moves: impl FnOnce() -> ArgumentMove) -> Self {
        if self.holds_nothing() && self.lent == Holdings::default() {
            return self;
        }
        let moves = moves();
        Self {
            held: moves.carry(self.held),
            lent: moves.carry(self.lent),
        }
    }

    pub fn holds_nothing(&self) -> bool {
        self.held == Holdings::default()
    }

    pub fn beneath(&self) -> Holdings {
        self.held.referent()
    }

    pub fn all(&self) -> Cow<'_, Holdings> {
        if self.lent == Holdings::default() {
            Cow::Borrowed(&self.held)
        } else if self.holds_nothing() {
            Cow::Borrowed(&self.lent)
        } else {
            Cow::Owned(self.held.clone().merged(self.lent.clone()))
        }
    }
}

impl From<PassedHoldings> for Holdings {
    fn from(passed: PassedHoldings) -> Self {
        passed.held.merged(passed.lent)
    }
}
