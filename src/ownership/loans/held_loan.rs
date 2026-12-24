use super::loan_depth::LoanDepth;
use super::loan_id::LoanId;
use super::part_moves::PartMoves;
use super::value_part::ValuePart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldLoan {
    pub depth: LoanDepth,
    pub part: ValuePart,
    pub loan: LoanId,
}

impl HeldLoan {
    pub fn shifted(self, offset: isize) -> Option<Self> {
        Some(Self {
            depth: self.depth.shifted(offset)?,
            ..self
        })
    }

    pub fn moved<'m>(self, moves: &'m PartMoves) -> impl Iterator<Item = Self> + 'm {
        (moves.placements()).filter_map(move |placement| {
            Some(Self {
                part: placement.placed(self.part)?,
                ..self
            })
        })
    }

    pub fn only_computes(&self) -> bool {
        self.part == ValuePart::COMPUTING
    }
}

impl From<LoanId> for HeldLoan {
    fn from(loan: LoanId) -> Self {
        Self {
            depth: LoanDepth::TOP,
            part: ValuePart::WHOLE,
            loan,
        }
    }
}
