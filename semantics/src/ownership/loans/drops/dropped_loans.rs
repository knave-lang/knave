use rustc_hash::FxHashMap;

use super::drop_ranges::DropRanges;
use crate::core::BindingId;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;

pub struct DroppedLoans<'e> {
    ranges: DropRanges<'e>,
    fills_by_loan: FxHashMap<LoanId, Vec<usize>>,
}

impl<'e> DroppedLoans<'e> {
    pub fn of(ranges: DropRanges<'e>, regions: &ValueRegions) -> Self {
        let mut fills_by_loan: FxHashMap<LoanId, Vec<usize>> = FxHashMap::default();
        for (index, fill) in ranges.fills().enumerate() {
            for loan in fill.loans_read_by_its_drop(regions) {
                fills_by_loan.entry(loan).or_default().push(index);
            }
        }
        Self {
            ranges,
            fills_by_loan,
        }
    }

    pub fn value_dropped_after(&self, point: PointId, loan: LoanId) -> Option<BindingId> {
        (self.fills_by_loan.get(&loan)?.iter())
            .find_map(|index| self.ranges.value_dropped_after(point, *index))
    }
}
