use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use super::receipts::Receipts;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    loans: Vec<Loan>,
    receipts: Receipts,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::new(self.loans.len());
        self.loans.push(Loan::new(lending, point));
        loan
    }

    pub fn receipts(&self) -> &Receipts {
        &self.receipts
    }

    pub fn receipts_mut(&mut self) -> &mut Receipts {
        &mut self.receipts
    }

    pub fn loan(&self, loan: LoanId) -> &Loan {
        &self.loans[loan.index()]
    }

    pub fn ids(&self) -> impl Iterator<Item = LoanId> + use<> {
        (0..self.loans.len()).map(LoanId::new)
    }

    pub fn lent_roots(&self) -> impl Iterator<Item = (LoanId, BindingId)> + '_ {
        self.loans
            .iter()
            .enumerate()
            .map(|(index, loan)| (LoanId::new(index), loan.lending().lent().root()))
    }
}
