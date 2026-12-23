use super::slot::Slot;
use super::slot_move::SlotMove;
use super::slot_path::SlotPath;
use super::slot_step::SlotStep;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotLinks {
    moves: Vec<SlotMove>,
}

impl SlotLinks {
    pub fn everywhere() -> Self {
        SlotMove::ANYWHERE.into()
    }

    pub fn unwrapping(position: usize) -> Self {
        let argument = Slot::TOP.step(SlotStep::Argument(position));
        if argument.is_exact() {
            SlotMove::subtree(argument.path(), SlotPath::TOP).into()
        } else {
            Self::everywhere()
        }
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
