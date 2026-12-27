use super::effect::Effect;
use super::loan_place::LoanPlace;

#[derive(Default)]
pub(super) struct Effects {
    changed: Vec<LoanPlace>,
    copied: Vec<LoanPlace>,
    borrowed: Vec<LoanPlace>,
    shows: bool,
    leaves: bool,
}

impl Effects {
    pub(super) fn record(&mut self, effect: Effect) {
        match effect {
            Effect::Changes(place) => self.changed.push(place),
            Effect::Copies(place) => self.copied.push(place),
            Effect::Borrows(place) => self.borrowed.push(place),
            Effect::Shows => self.shows = true,
            Effect::Leaves => self.leaves = true,
        }
    }

    pub(super) fn into_each(self) -> impl Iterator<Item = Effect> {
        let shows = self.shows.then_some(Effect::Shows);
        let leaves = self.leaves.then_some(Effect::Leaves);
        (self.changed.into_iter().map(Effect::Changes))
            .chain(self.copied.into_iter().map(Effect::Copies))
            .chain(self.borrowed.into_iter().map(Effect::Borrows))
            .chain(shows)
            .chain(leaves)
    }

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

    pub(super) fn show_an_order(&self, other: &Self) -> bool {
        self.shows && other.shows || self.is_cut_off_by(other) || other.is_cut_off_by(self)
    }

    fn change_a_read_of(&self, other: &Self) -> bool {
        self.change_a_borrow_of(other) || other.copied.iter().any(|place| self.change(place))
    }

    fn change_a_borrow_of(&self, other: &Self) -> bool {
        (other.borrowed.iter().chain(&other.changed)).any(|place| self.change(place))
    }

    fn is_cut_off_by(&self, other: &Self) -> bool {
        other.leaves && !self.changed.is_empty()
    }
}

impl Extend<Effect> for Effects {
    fn extend<E: IntoIterator<Item = Effect>>(&mut self, effects: E) {
        for effect in effects {
            self.record(effect);
        }
    }
}
