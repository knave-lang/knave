use rustc_hash::FxHashSet;

use super::body_record::BodyRecord;
use super::loan_id::LoanId;
use super::loan_place::RootTie;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct LoanReach<'b> {
    record: &'b BodyRecord<'b>,
    loan: LoanId,
}

impl<'b> LoanReach<'b> {
    pub fn new(record: &'b BodyRecord<'b>, loan: LoanId) -> Self {
        Self { record, loan }
    }

    pub fn reaches(&self, point: PointId, holder: BindingId) -> bool {
        let mut reached = FxHashSet::default();
        let mut pending = vec![self.record.loans.loan(self.loan).made_at()];
        while let Some(passed) = pending.pop() {
            if passed == point {
                return true;
            }
            let continues = !self.is_replaced(holder, passed) && !self.loses_its_reference(passed);
            if reached.insert(passed) && continues {
                pending.extend(self.record.graph.facts(passed).successors());
            }
        }
        false
    }

    fn loses_its_reference(&self, point: PointId) -> bool {
        let lending = self.record.loans.loan(self.loan).lending();
        lending.is_some_and(|lending| {
            let place = lending.lent().place();
            place.tie() == RootTie::Outlives && self.record.graph.defines(point, place.root())
        })
    }

    fn is_replaced(&self, holder: BindingId, point: PointId) -> bool {
        (self.record.outlived.overwritten.iter())
            .filter(|overwrite| overwrite.replaces(holder, point))
            .any(|overwrite| {
                let held = self.record.regions.of_holdings(&overwrite.held);
                !held.contains(&self.loan)
            })
    }
}
