use super::call_wait::CallWait;
use crate::ownership::loans::pending::PointRange;
use crate::ownership::loans::point_id::PointId;

pub struct LoanLife {
    made_at: PointId,
    passed: Vec<PointRange>,
}

impl LoanLife {
    pub fn starting_at(made_at: PointId) -> Self {
        Self {
            made_at,
            passed: Vec::new(),
        }
    }

    pub fn made_at(&self) -> PointId {
        self.made_at
    }

    pub fn pass_over(&mut self, wait: CallWait) {
        let first = wait.evaluated_at.next().max(self.made_at);
        self.passed.push(PointRange::new(first, wait.called_at));
    }

    pub fn is_passed_at(&self, point: PointId) -> bool {
        self.passed.iter().any(|range| range.contains(point))
    }
}
