use rustc_hash::FxHashSet;

use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    loans: Vec<Loan>,
    lent_as_mut: FxHashSet<BindingId>,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::new(self.loans.len());
        if lending.is_exclusive() {
            self.lent_as_mut.insert(lending.lent().root());
        }
        self.loans.push(Loan::new(lending, point));
        loan
    }

    pub fn lends_as_mut(&self, root: BindingId) -> bool {
        self.lent_as_mut.contains(&root)
    }

    pub fn loan_mut(&mut self, loan: LoanId) -> &mut Loan {
        &mut self.loans[loan.index()]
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
