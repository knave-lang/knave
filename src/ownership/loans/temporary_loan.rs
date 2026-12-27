use super::holdings::{Holdings, HoldingsMarker};
use super::lender::Lender;
use super::recorded_loan::RecordedLoan;
use crate::types::TypedExpr;

pub struct TemporaryLoan<'w> {
    value: &'w TypedExpr,
}

impl<'w> TemporaryLoan<'w> {
    pub fn of(value: &'w TypedExpr) -> Self {
        Self { value }
    }

    pub fn held_by(self, lender: &mut Lender<'_, 'w>) -> Holdings {
        let held = lender.hold(RecordedLoan::Temporary(self.value));
        if self.value.ty.is_held_as_view() {
            HoldingsMarker::from(held).mark_possible()
        } else {
            held
        }
    }
}
