use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::part_moves::PartMoves;

pub struct ArgumentMove {
    kept: KeptCaptures,
    moves: PartMoves,
}

impl ArgumentMove {
    pub fn of_items(moves: PartMoves) -> Self {
        Self {
            kept: KeptCaptures::Items,
            moves,
        }
    }

    pub fn carry(&self, held: Holdings) -> Holdings {
        let moved = held.moved(&self.moves);
        if self.kept == KeptCaptures::All {
            moved
        } else {
            moved.narrowed(self.kept)
        }
    }
}

impl From<PartMoves> for ArgumentMove {
    fn from(moves: PartMoves) -> Self {
        Self {
            kept: KeptCaptures::All,
            moves,
        }
    }
}
