use rustc_hash::FxHashSet;

use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    lent: Vec<Loan>,
    captured: Vec<Loan>,
    lent_as_mut: FxHashSet<BindingId>,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Lent(self.lent.len());
        let noted = self.noted(lending, point);
        self.lent.push(noted);
        loan
    }

    pub fn record_captured(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Captured(self.captured.len());
        let noted = self.noted(lending, point);
        self.captured.push(noted);
        loan
    }

    fn noted(&mut self, lending: Lending, point: PointId) -> Loan {
        let lent = lending.lent();
        if lent.is_exclusive() {
            self.lent_as_mut.insert(lent.root());
        }
        Loan::new(lending, point)
    }

    pub fn is_empty(&self) -> bool {
        self.lent.is_empty() && self.captured.is_empty()
    }

    pub fn lends_as_mut(&self, root: BindingId) -> bool {
        self.lent_as_mut.contains(&root)
    }

    pub fn loan_mut(&mut self, loan: LoanId) -> &mut Loan {
        match loan {
            LoanId::Lent(index) => &mut self.lent[index],
            LoanId::Captured(index) => &mut self.captured[index],
        }
    }

    pub fn loan(&self, loan: LoanId) -> &Loan {
        match loan {
            LoanId::Lent(index) => &self.lent[index],
            LoanId::Captured(index) => &self.captured[index],
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = LoanId> + use<> {
        let lent = (0..self.lent.len()).map(LoanId::Lent);
        lent.chain((0..self.captured.len()).map(LoanId::Captured))
    }
}
