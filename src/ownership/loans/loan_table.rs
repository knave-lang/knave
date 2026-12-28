use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;

#[derive(Default)]
pub struct LoanTable {
    loans: Vec<LentStorage>,
}

enum LentStorage {
    Place(Loan),
    Temporary,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        self.add(LentStorage::Place(Loan::new(lending, point)))
    }

    pub fn record_temporary(&mut self) -> LoanId {
        self.add(LentStorage::Temporary)
    }

    fn add(&mut self, storage: LentStorage) -> LoanId {
        let loan = LoanId::new(self.loans.len());
        self.loans.push(storage);
        loan
    }

    pub fn place(&self, loan: LoanId) -> Option<&Loan> {
        match &self.loans[loan.index()] {
            LentStorage::Place(place) => Some(place),
            LentStorage::Temporary => None,
        }
    }

    pub fn places(&self) -> impl Iterator<Item = (LoanId, &Loan)> {
        (0..self.loans.len())
            .map(LoanId::new)
            .filter_map(|loan| Some((loan, self.place(loan)?)))
    }
}
