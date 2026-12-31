use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    lent: Vec<Loan>,
    captured: Vec<Loan>,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Lent(self.lent.len());
        self.lent.push(Loan::new(lending, point));
        loan
    }

    pub fn record_captured(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Captured(self.captured.len());
        self.captured.push(Loan::new(lending, point));
        loan
    }

    pub fn is_empty(&self) -> bool {
        self.lent.is_empty() && self.captured.is_empty()
    }

    pub fn place(&self, loan: LoanId) -> Option<&Loan> {
        match loan {
            LoanId::Lent(index) => self.lent.get(index),
            LoanId::Captured(index) => self.captured.get(index),
            LoanId::Temporary(_) => None,
        }
    }

    pub fn places(&self) -> impl Iterator<Item = (LoanId, &Loan)> {
        let lent = (self.lent.iter().enumerate()).map(|(index, loan)| (LoanId::Lent(index), loan));
        let captured =
            (self.captured.iter().enumerate()).map(|(index, loan)| (LoanId::Captured(index), loan));
        lent.chain(captured)
    }

    pub fn lender_of(&self, loan: LoanId) -> Option<BindingId> {
        Some(self.place(loan)?.lending().lent().root())
    }
}
