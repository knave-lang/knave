use super::lending::Lending;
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

    pub fn made_at(&self) -> PointId {
        self.made_at
    }

    pub fn may_be_pending_at(&self, point: PointId) -> bool {
        !self.lending.lent().is_exclusive() || self.made_at < point
    }

    pub fn source_order(&self) -> (usize, usize) {
        let span = self.lending.lent().span();
        (span.source().index(), span.range().start)
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        self.lending.written(names)
    }
}
