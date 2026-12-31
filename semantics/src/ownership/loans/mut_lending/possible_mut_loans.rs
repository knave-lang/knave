use super::roots_lent_as_mut::RootsLentAsMut;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::loop_heads::LoopHeads;

pub struct PossibleMutLoans<'b, 'w> {
    lent: &'b RootsLentAsMut,
    loops: &'b LoopHeads<'w>,
}

impl<'b, 'w> PossibleMutLoans<'b, 'w> {
    pub fn new(lent: &'b RootsLentAsMut, loops: &'b LoopHeads<'w>) -> Self {
        Self { lent, loops }
    }

    pub fn may_include(&self, place: &LoanPlace) -> bool {
        self.loops.innermost_head().is_some() || self.lent.include(place.root())
    }
}
