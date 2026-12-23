use super::lending::Lending;
use super::loan::Loan;
use super::loan_id::LoanId;
use super::point_id::PointId;
use super::probed_value::ProbedLayer;
use super::recorded_loan::RecordedLoan;
use crate::core::BindingId;
use crate::types::TypedExpr;

#[derive(Default)]
pub struct LoanTable<'w> {
    loans: Vec<RecordedLoan<'w>>,
}

impl<'w> LoanTable<'w> {
    pub fn record(&mut self, lending: Lending, point: PointId) -> LoanId {
        self.push(RecordedLoan::Place(Loan::new(lending, point)))
    }

    pub fn record_temporary(&mut self, value: &'w TypedExpr) -> LoanId {
        let id = LoanId::of_temporary(self.loans.len());
        self.loans.push(RecordedLoan::Temporary(value));
        id
    }

    pub fn record_probe(&mut self, layer: ProbedLayer) -> LoanId {
        self.push(RecordedLoan::Probe(layer))
    }

    fn push(&mut self, loan: RecordedLoan<'w>) -> LoanId {
        let id = LoanId::new(self.loans.len());
        self.loans.push(loan);
        id
    }

    pub fn recorded(&self, loan: LoanId) -> &RecordedLoan<'w> {
        &self.loans[loan.index()]
    }

    pub fn place_loan(&self, loan: LoanId) -> Option<&Loan> {
        self.recorded(loan).of_place()
    }

    pub fn place_loans(&self) -> impl Iterator<Item = LoanId> + '_ {
        self.lent_roots().map(|(loan, _)| loan)
    }

    pub fn lent_roots(&self) -> impl Iterator<Item = (LoanId, BindingId)> + '_ {
        self.loans
            .iter()
            .enumerate()
            .filter_map(|(index, loan)| Some((LoanId::new(index), loan.of_place()?)))
            .map(|(id, loan)| (id, loan.lending().lent().root()))
    }
}
