use super::holdings::Holdings;
use super::lending::Lending;
use super::lent_temporary_value::LentTemporaryValue;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Default)]
pub struct LoanTable {
    loans: Vec<Loan>,
    temporaries: Vec<LoanId>,
}

impl LoanTable {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        self.push(Loan::of_place(lending, point))
    }

    pub fn record_temporary(&mut self, temporary: LentTemporaryValue, point: PointId) -> LoanId {
        let loan = self.push(Loan::of_temporary(temporary, point));
        self.temporaries.push(loan);
        loan
    }

    fn push(&mut self, loan: Loan) -> LoanId {
        let id = LoanId::new(self.loans.len());
        self.loans.push(loan);
        id
    }

    pub fn loan(&self, loan: LoanId) -> &Loan {
        &self.loans[loan.index()]
    }

    pub fn temporaries(&self) -> &[LoanId] {
        &self.temporaries
    }

    pub fn temporaries_in(&self, held: &Holdings) -> Holdings {
        held.loans()
            .map(|(_, loan)| loan)
            .filter(|loan| self.loan(*loan).temporary().is_some())
            .map(Holdings::from)
            .fold(Holdings::default(), Holdings::merged)
    }

    pub fn lent_roots(&self) -> impl Iterator<Item = (LoanId, BindingId)> + '_ {
        self.loans
            .iter()
            .enumerate()
            .filter_map(|(index, loan)| Some((LoanId::new(index), loan.lending()?.lent().root())))
    }
}
