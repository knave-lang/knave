mod capture_record;

pub use capture_record::CaptureRecord;

use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use crate::core::BindingId;

#[derive(Default)]
pub struct TakenCaptures {
    captured_locals: Vec<BindingId>,
    moved_or_changed: Vec<LoanPlace>,
    copies: Vec<PlaceAccess>,
    changed_locals: Vec<BindingId>,
    unreported_locals: Vec<BindingId>,
}

impl TakenCaptures {
    pub fn captured_locals(&self) -> &[BindingId] {
        &self.captured_locals
    }

    pub fn moved_or_changed(&self) -> &[LoanPlace] {
        &self.moved_or_changed
    }

    pub fn copies(&self) -> &[PlaceAccess] {
        &self.copies
    }

    pub fn changed_locals(&self) -> &[BindingId] {
        &self.changed_locals
    }

    pub fn take_without_a_report(&self, local: BindingId) -> bool {
        self.unreported_locals.contains(&local)
    }

    pub fn change_or_take_without_a_report(&self) -> bool {
        !self.changed_locals.is_empty() || !self.unreported_locals.is_empty()
    }
}
