use super::loan::Loan;
use super::probed_value::ProbedLayer;
use crate::types::TypedExpr;

pub enum RecordedLoan<'w> {
    Place(Loan),
    Temporary(&'w TypedExpr),
    Probe(ProbedLayer),
}

impl RecordedLoan<'_> {
    pub fn of_place(&self) -> Option<&Loan> {
        match self {
            Self::Place(loan) => Some(loan),
            Self::Temporary(_) | Self::Probe(_) => None,
        }
    }
}
