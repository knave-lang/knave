use super::loan_place::LoanPlace;

#[derive(Default)]
pub(super) struct Effects {
    pub(super) changed: Vec<LoanPlace>,
    pub(super) copied: Vec<LoanPlace>,
    pub(super) borrowed: Vec<LoanPlace>,
    pub(super) acts: bool,
}

impl Effects {
    pub(super) fn change(&self, place: &LoanPlace) -> bool {
        self.changed.iter().any(|changed| changed.overlaps(place))
    }

    pub(super) fn meet(&self, other: &Self) -> bool {
        self.change_a_read_of(other) || other.change_a_read_of(self) || self.acts && other.acts
    }

    pub(super) fn tie_a_closure(&self, later: &Self) -> bool {
        self.change_a_read_of(later) || later.change_a_borrow_of(self) || self.acts && later.acts
    }

    fn change_a_read_of(&self, other: &Self) -> bool {
        self.change_a_borrow_of(other) || other.copied.iter().any(|place| self.change(place))
    }

    fn change_a_borrow_of(&self, other: &Self) -> bool {
        (other.borrowed.iter().chain(&other.changed)).any(|place| self.change(place))
    }
}
