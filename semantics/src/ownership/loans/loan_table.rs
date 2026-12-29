use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use super::roots_lent_as_mut::RootsLentAsMut;

#[derive(Default)]
pub struct LoanTable {
    lent: Vec<Loan>,
    captured: Vec<Loan>,
    lent_as_mut: RootsLentAsMut,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Lent(self.lent.len());
        self.lent_as_mut.note_exclusive(lending.lent());
        self.lent.push(Loan::new(lending, point));
        loan
    }

    pub fn record_captured(&mut self, lending: Lending, point: PointId) -> LoanId {
        let loan = LoanId::Captured(self.captured.len());
        self.lent_as_mut.note_exclusive(lending.lent());
        self.captured.push(Loan::new(lending, point));
        loan
    }

    pub fn is_empty(&self) -> bool {
        self.lent.is_empty() && self.captured.is_empty()
    }

    pub fn roots_lent_as_mut(&self) -> &RootsLentAsMut {
        &self.lent_as_mut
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
