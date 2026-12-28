use super::lending::Lending;
use super::loan_kind::SharedLoan;
use super::loan_names::LoanNames;
use super::point_id::PointId;

pub struct Loan {
    lending: Lending,
    made_at: PointId,
}

impl Loan {
    pub fn new(lending: Lending, made_at: PointId) -> Self {
        Self { lending, made_at }
    }

    pub fn lending(&self) -> &Lending {
        &self.lending
    }

    pub fn is_exclusive(&self) -> bool {
        let access = self.lending.access();
        access.excluding(access.place(), &SharedLoan).is_some()
    }

    pub fn made_at(&self) -> PointId {
        self.made_at
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.lending.lent().source_order()
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        self.lending.written(names)
    }
}
