use super::holdings::Holdings;
use super::kept_captures::KeptCaptures;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;

pub enum ArgumentMove {
    Whole(PartMoves),
    Items(PartMoves),
    CopiedReferences(PartMoves),
    CopiedItems(PartMoves),
}

impl ArgumentMove {
    pub fn carry(&self, held: Holdings) -> Holdings {
        match self {
            Self::Whole(moves) => held.moved(moves),
            Self::Items(moves) => held.moved(moves).narrowed(KeptCaptures::Items),
            Self::CopiedReferences(moves) => held.referent().moved(moves),
            Self::CopiedItems(moves) => {
                let copied = held.referent().moved(moves);
                copied.merged(held.moved(&PartPlacement::COMPUTING.into()))
            }
        }
    }
}
