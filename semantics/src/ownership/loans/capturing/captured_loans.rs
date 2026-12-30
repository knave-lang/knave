use crate::ownership::loans::kept_captures::KeptCaptures;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::sorted_set::SortedSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapturedLoans {
    all: SortedSet<LoanId>,
    result_captures: SortedSet<LoanId>,
}

impl CapturedLoans {
    pub fn new(all: SortedSet<LoanId>, result_captures: SortedSet<LoanId>) -> Self {
        Self {
            all,
            result_captures,
        }
    }

    pub fn keep(&self, kept: KeptCaptures, loan: LoanId) -> bool {
        match kept {
            KeptCaptures::All => true,
            KeptCaptures::ResultCaptures => {
                !self.all.contains(&loan) || self.result_captures.contains(&loan)
            }
            KeptCaptures::Nothing => !self.all.contains(&loan),
        }
    }

    pub fn result_captures(&self) -> &SortedSet<LoanId> {
        &self.result_captures
    }

    pub fn extend(&mut self, other: &Self) {
        self.all.extend(other.all.iter());
        self.result_captures.extend(other.result_captures.iter());
    }
}
