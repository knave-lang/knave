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
        let loan = LoanId::new(self.lent.len());
        self.lent.push(Loan::new(lending, point));
        loan
    }

    pub fn record_captured(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::captured(self.captured.len());
        self.captured.push(Loan::new(lending, point));
        loan
    }

    pub fn is_empty(&self) -> bool {
        self.lent.is_empty() && self.captured.is_empty()
    }

    pub fn loan(&self, loan: LoanId) -> &Loan {
        match loan.captured_index() {
            Some(captured) => &self.captured[captured],
            None => &self.lent[loan.index()],
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = LoanId> + use<> {
        let lent = (0..self.lent.len()).map(LoanId::new);
        lent.chain((0..self.captured.len()).map(LoanId::captured))
    }

    pub fn lender_of(&self, loan: LoanId) -> BindingId {
        self.loan(loan).lending().lent().root()
    }

    pub fn lent_roots(&self) -> impl Iterator<Item = (LoanId, BindingId)> + '_ {
        self.ids().map(|loan| (loan, self.lender_of(loan)))
    }
}
