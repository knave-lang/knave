use super::used_place::UsedPlace;
use crate::types::TypedExpr;

pub(super) struct HeldLoan<'e> {
    place: UsedPlace<'e>,
    allows_reads: bool,
}

impl<'e> HeldLoan<'e> {
    pub(super) fn started_before_the_call(place: UsedPlace<'e>) -> Self {
        Self {
            place,
            allows_reads: false,
        }
    }

    pub(super) fn started_by_the_call(place: UsedPlace<'e>) -> Self {
        Self {
            place,
            allows_reads: true,
        }
    }

    pub(super) fn is_broken_by(&self, value: &TypedExpr) -> bool {
        self.place.is_used_by(value) && (!self.allows_reads || self.place.is_changed_by(value))
    }
}
