use super::lending::Lending;
use super::loan_names::LoanNames;
use super::point_id::PointId;
use super::point_range::PointRange;

pub struct Loan {
    lending: Lending,
    made_at: PointId,
    passed: Vec<PointRange>,
}

impl Loan {
    pub fn new(lending: Lending, made_at: PointId) -> Self {
        Self {
            lending,
            made_at,
            passed: Vec::new(),
        }
    }

    pub fn lending(&self) -> &Lending {
        &self.lending
    }

    pub fn made_at(&self) -> PointId {
        self.made_at
    }

    pub fn pass_from(&mut self, evaluated_at: PointId, call: PointId) {
        let first = evaluated_at.next().max(self.made_at);
        self.passed.push(PointRange::new(first, call));
    }

    pub fn is_passed_at(&self, point: PointId) -> bool {
        self.passed.iter().any(|range| range.contains(point))
    }

    pub fn source_order(&self) -> (usize, usize) {
        self.lending.lent().source_order()
    }

    pub fn written(&self, names: &LoanNames<'_>) -> String {
        self.lending.written(names)
    }
}
