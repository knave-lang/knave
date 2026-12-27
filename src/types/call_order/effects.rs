use super::loan_place::LoanPlace;

#[derive(Default)]
pub(super) struct Effects {
    pub(super) changed: Vec<LoanPlace>,
    pub(super) copied: Vec<LoanPlace>,
    pub(super) borrowed: Vec<LoanPlace>,
    pub(super) shows: bool,
    pub(super) leaves: bool,
}

impl Effects {
    pub(super) fn change(&self, place: &LoanPlace) -> bool {
        self.changed.iter().any(|changed| changed.overlaps(place))
    }

    pub(super) fn meet(&self, other: &Self) -> bool {
        self.share_a_change(other) || self.show_an_order(other)
    }

    pub(super) fn share_a_change(&self, other: &Self) -> bool {
        self.change_a_read_of(other) || other.change_a_read_of(self)
    }

    pub(super) fn share_a_change_as_a_closure(&self, later: &Self) -> bool {
        self.change_a_read_of(later) || later.change_a_borrow_of(self)
    }

    fn change_a_read_of(&self, other: &Self) -> bool {
        self.change_a_borrow_of(other) || other.copied.iter().any(|place| self.change(place))
    }

    fn change_a_borrow_of(&self, other: &Self) -> bool {
        (other.borrowed.iter().chain(&other.changed)).any(|place| self.change(place))
    }

    pub(super) fn show_an_order(&self, other: &Self) -> bool {
        self.shows && other.shows || self.is_cut_off_by(other) || other.is_cut_off_by(self)
    }

    fn is_cut_off_by(&self, other: &Self) -> bool {
        other.leaves && (self.shows || self.leaves || !self.changed.is_empty())
    }
}
