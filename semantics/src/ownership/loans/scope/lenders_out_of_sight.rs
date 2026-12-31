use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loans::body_record::BodyRecord;

pub struct LendersOutOfSight<'b> {
    of_unseen_holders: FxHashSet<BindingId>,
    of_lost_borrows: &'b FxHashSet<BindingId>,
}

impl<'b> LendersOutOfSight<'b> {
    pub fn of(record: &'b BodyRecord<'_>) -> Self {
        let lent_unseen = (record.regions.held())
            .filter(|(holder, _)| record.unseen_holders.contains(holder))
            .filter_map(|(_, loan)| record.loans.lender_of(loan));
        Self {
            of_unseen_holders: lent_unseen.collect(),
            of_lost_borrows: record.restored.lenders(),
        }
    }

    pub fn include(&self, lender: BindingId) -> bool {
        self.of_unseen_holders.contains(&lender) || self.of_lost_borrows.contains(&lender)
    }
}
