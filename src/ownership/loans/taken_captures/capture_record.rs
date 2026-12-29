use super::TakenCaptures;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;

#[derive(Default)]
pub struct CaptureRecord {
    taken: TakenCaptures,
}

impl CaptureRecord {
    pub fn add_moved(&mut self, place: LoanPlace) {
        self.taken.captured_locals.push(place.root());
        self.taken.moved_or_changed.push(place);
    }

    pub fn add_copy(&mut self, copy: PlaceAccess) {
        self.taken.captured_locals.push(copy.place().root());
        self.taken.copies.push(copy);
    }

    pub fn add_change(&mut self, place: LoanPlace) {
        self.taken.changed_locals.push(place.root());
        self.taken.moved_or_changed.push(place);
    }

    pub fn add_unreported(&mut self, place: LoanPlace) {
        self.taken.unreported_locals.push(place.root());
        self.taken.moved_or_changed.push(place);
    }

    pub fn finished(self) -> TakenCaptures {
        self.taken
    }
}
