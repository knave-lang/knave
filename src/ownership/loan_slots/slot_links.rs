use super::slot::Slot;
use super::slot_move::SlotMove;

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct SlotLinks {
    moves: Vec<SlotMove>,
}

impl SlotLinks {
    pub fn everywhere() -> Self {
        SlotMove::ANYWHERE.into()
    }

    pub fn is_empty(&self) -> bool {
        self.moves.is_empty()
    }

    pub fn moves(&self) -> impl Iterator<Item = SlotMove> + '_ {
        self.moves.iter().copied()
    }

    pub fn carry(&self, slot: Slot) -> impl Iterator<Item = Slot> + '_ {
        self.moves().filter_map(move |link| link.carry(slot))
    }

    pub fn then(&self, next: &Self) -> Self {
        self.moves()
            .flat_map(|first| next.moves().filter_map(move |second| first.then(second)))
            .collect()
    }

    pub fn merged(mut self, other: Self) -> Self {
        self.moves.extend(other.moves);
        self
    }

    pub fn reversed(&self) -> Self {
        self.moves().map(SlotMove::reversed).collect()
    }
}

impl From<SlotMove> for SlotLinks {
    fn from(link: SlotMove) -> Self {
        Self { moves: vec![link] }
    }
}

impl FromIterator<SlotMove> for SlotLinks {
    fn from_iter<T: IntoIterator<Item = SlotMove>>(moves: T) -> Self {
        Self {
            moves: moves.into_iter().collect(),
        }
    }
}
