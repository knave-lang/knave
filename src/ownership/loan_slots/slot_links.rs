use super::slot::Slot;
use super::slot_move::SlotMove;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SlotLinks {
    first: Option<SlotMove>,
    others: Vec<SlotMove>,
}

impl SlotLinks {
    pub fn everywhere() -> Self {
        SlotMove::ANYWHERE.into()
    }

    pub fn out_of_references(references: usize) -> Self {
        let out_of_one = Self::from_iter([SlotMove::ONTO_THE_TOP, SlotMove::TO_THE_REFERENT]);
        (0..references).fold(SlotMove::STAY.into(), |links: Self, _| {
            links.then(&out_of_one)
        })
    }

    pub fn is_empty(&self) -> bool {
        self.first.is_none()
    }

    fn add(&mut self, link: SlotMove) {
        if self.first.is_none() {
            self.first = Some(link);
            return;
        }
        if self.others.is_empty() {
            self.others.reserve_exact(1);
        }
        self.others.push(link);
    }

    pub fn moves(&self) -> impl Iterator<Item = SlotMove> + '_ {
        self.first.into_iter().chain(self.others.iter().copied())
    }

    pub fn carry(&self, slot: Slot) -> impl Iterator<Item = Slot> + '_ {
        self.moves().filter_map(move |link| link.carry(slot))
    }

    pub fn then(&self, next: &Self) -> Self {
        if *self == SlotMove::STAY.into() {
            return next.clone();
        }
        let mut links = Self::default();
        for first in self.moves() {
            for second in next.moves() {
                links.extend(first.then(second));
            }
        }
        links
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.extend(other.moves());
        self
    }

    pub fn reversed(&self) -> Self {
        self.moves().map(SlotMove::reversed).collect()
    }
}

impl From<SlotMove> for SlotLinks {
    fn from(link: SlotMove) -> Self {
        Self {
            first: Some(link),
            others: Vec::new(),
        }
    }
}

impl Extend<SlotMove> for SlotLinks {
    fn extend<T: IntoIterator<Item = SlotMove>>(&mut self, moves: T) {
        for link in moves {
            self.add(link);
        }
    }
}

impl FromIterator<SlotMove> for SlotLinks {
    fn from_iter<T: IntoIterator<Item = SlotMove>>(moves: T) -> Self {
        let mut links = Self::default();
        links.extend(moves);
        links
    }
}

#[cfg(test)]
mod tests {
    use super::SlotLinks;
    use crate::ownership::loan_slots::{Slot, SlotStep};

    #[test]
    fn a_hidden_reference_keeps_its_loan_and_what_outlives_it_at_the_top() {
        let links = SlotLinks::out_of_references(1);
        let half = Slot::TOP.step(SlotStep::Argument(1));
        let half_behind_the_reference = Slot::REFERENT.step(SlotStep::Argument(1));
        assert!(links.carry(Slot::TOP).eq([Slot::TOP]));
        assert!(links.carry(half_behind_the_reference).eq([Slot::TOP, half]));
    }

    #[test]
    fn a_value_with_no_hidden_reference_keeps_its_slots() {
        let links = SlotLinks::out_of_references(0);
        let half = Slot::REFERENT.step(SlotStep::Argument(1));
        assert!(links.carry(half).eq([half]));
    }
}
