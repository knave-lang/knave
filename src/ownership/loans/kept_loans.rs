use rustc_hash::FxHashMap;

use super::holdings::Holdings;
use super::loan_id::LoanId;
use super::point_id::PointId;
use crate::core::BindingId;
use crate::types::{TypedAssignment, WholeWrite};

#[derive(Default)]
pub struct KeptLoans {
    kept: Vec<LoanId>,
    replaced_at: FxHashMap<BindingId, Vec<PointId>>,
}

impl KeptLoans {
    pub fn keep(&mut self, passed: &Holdings) {
        self.kept.extend(passed.loans().map(|(_, loan)| loan));
    }

    pub fn end_at(&mut self, assignment: &TypedAssignment, point: PointId) {
        if let Some(replaced) = WholeWrite::of(assignment).and_then(|write| write.local()) {
            self.replaced_at.entry(replaced).or_default().push(point);
        }
    }

    pub fn ids(&self) -> impl Iterator<Item = LoanId> + '_ {
        self.kept.iter().copied()
    }

    pub fn end_for(&self, owner: BindingId, point: PointId) -> bool {
        (self.replaced_at.get(&owner)).is_some_and(|points| points.contains(&point))
    }
}
