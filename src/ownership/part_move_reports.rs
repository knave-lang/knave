use super::found_move::FoundMove;
use crate::diagnostic::Diagnostics;

#[derive(Default)]
pub struct PartMoveReports {
    decided: Diagnostics,
    undecided: Diagnostics,
}

impl PartMoveReports {
    pub fn of(moves: impl Iterator<Item = FoundMove>) -> Self {
        let mut reports = Self::default();
        for found in moves {
            if found.is_decided {
                reports.decided.push(found.diagnostic);
            } else {
                reports.undecided.push(found.diagnostic);
            }
        }
        reports
    }

    pub fn undecided(undecided: Diagnostics) -> Self {
        Self {
            decided: Diagnostics::default(),
            undecided,
        }
    }

    pub fn extend(&mut self, other: Self) {
        self.decided.extend(other.decided);
        self.undecided.extend(other.undecided);
    }

    pub fn into_decided(self) -> Diagnostics {
        self.decided
    }

    pub fn into_all(mut self) -> Diagnostics {
        self.decided.extend(self.undecided);
        self.decided
    }

    pub fn split_decided(self) -> (Diagnostics, Self) {
        (self.decided, Self::undecided(self.undecided))
    }
}
