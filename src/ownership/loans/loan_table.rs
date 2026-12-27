use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    loans: Vec<Loan>,
    lends_a_capture: bool,
    lends_as_mut: bool,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::new(self.loans.len());
        self.lends_a_capture |= lending.lent().origin().is_captured();
        self.lends_as_mut |= lending.is_exclusive();
        self.loans.push(Loan::new(lending, point));
        loan
    }

    pub fn is_empty(&self) -> bool {
        self.loans.is_empty()
    }

    pub fn lends_a_capture(&self) -> bool {
        self.lends_a_capture
    }

    pub fn lends_as_mut(&self) -> bool {
        self.lends_as_mut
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
