use super::kept_loans::KeptLoans;
use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    lent: Vec<Loan>,
    captured: Vec<Loan>,
    kept: KeptLoans,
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

    pub fn loan(&self, loan: LoanId) -> &Loan {
        match loan {
            LoanId::Lent(index) => &self.lent[index],
            LoanId::Captured(index) => &self.captured[index],
        }
    }

    pub fn kept(&self) -> &KeptLoans {
        &self.kept
    }

    pub fn kept_mut(&mut self) -> &mut KeptLoans {
        &mut self.kept
    }

    pub fn ids(&self) -> impl Iterator<Item = LoanId> + use<> {
        let lent = (0..self.lent.len()).map(LoanId::Lent);
        lent.chain((0..self.captured.len()).map(LoanId::Captured))
    }

    pub fn lender_of(&self, loan: LoanId) -> BindingId {
        self.loan(loan).lending().lent().root()
    }

    pub fn lent_roots(&self) -> impl Iterator<Item = (LoanId, BindingId)> + '_ {
        self.ids().map(|loan| (loan, self.lender_of(loan)))
    }
}
