use super::kept_captures::KeptCaptures;
use super::loan_depth::LoanDepth;
use super::loan_hold::LoanHold;
use super::loan_id::LoanId;
use super::part_moves::PartMoves;
use super::value_part::ValuePart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeldLoan {
    pub depth: LoanDepth,
    pub part: ValuePart,
    pub loan: LoanId,
    pub hold: LoanHold,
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

    pub fn held_as(self, hold: LoanHold) -> Self {
        Self { hold, ..self }
    }

    pub fn is_kept(&self, kept: KeptCaptures) -> bool {
        kept.include(self.hold) && (kept.include_what_computes() || !self.only_computes())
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
            hold: LoanHold::Outright,
        }
    }
}
