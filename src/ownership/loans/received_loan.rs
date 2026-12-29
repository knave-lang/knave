use super::loan_id::LoanId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReceivedLoan {
    Used(LoanId),
    Enclosed(LoanId),
}
