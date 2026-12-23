use super::passage::Passage;
use super::sought_borrow::SoughtBorrow;

#[derive(Clone, Copy)]
pub(super) struct FoundBorrow {
    pub passage: Passage,
    pub is_short: bool,
}

impl FoundBorrow {
    pub(super) const POSSIBLY_LONG: Self = Self {
        passage: Passage::Possible,
        is_short: false,
    };
}

pub(super) struct FoundBorrows {
    found: Vec<FoundBorrow>,
}

impl FoundBorrows {
    pub(super) fn new(found: Vec<FoundBorrow>) -> Self {
        Self { found }
    }

    pub(super) fn make_short(&self, sought: SoughtBorrow) -> bool {
        if sought.is_in_a_part || !self.has_a_certain_one() {
            self.are_all_short()
        } else {
            (self.found.iter()).any(|borrow| borrow.passage == Passage::Certain && borrow.is_short)
        }
    }

    fn has_a_certain_one(&self) -> bool {
        (self.found.iter()).any(|borrow| borrow.passage == Passage::Certain)
    }

    fn are_all_short(&self) -> bool {
        !self.found.is_empty() && self.found.iter().all(|borrow| borrow.is_short)
    }
}
