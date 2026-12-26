use super::loan::Loan;
use super::loan_id::LoanId;
use super::probed_value::ProbedLayer;
use crate::types::TypedExpr;

pub enum RecordedLoan<'w> {
    Place(Loan),
    Temporary(&'w TypedExpr),
    Probe(ProbedLayer),
}

impl RecordedLoan<'_> {
    pub fn id_at(&self, index: usize) -> LoanId {
        match self {
            Self::Temporary(_) => LoanId::of_temporary(index),
            Self::Place(_) | Self::Probe(_) => LoanId::new(index),
        }
    }

    pub fn of_place(&self) -> Option<&Loan> {
        match self {
            Self::Place(loan) => Some(loan),
            Self::Temporary(_) | Self::Probe(_) => None,
        }
    }

    pub fn of_temporary(&self) -> Option<&TypedExpr> {
        match self {
            Self::Temporary(value) => Some(value),
            Self::Place(_) | Self::Probe(_) => None,
        }
    }
}
