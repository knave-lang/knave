use crate::core::{BindingArena, BindingId};
use crate::ownership::loans::loan_place::LoanPlace;

pub struct PlaceNames<'p> {
    bindings: &'p BindingArena,
}

impl<'p> PlaceNames<'p> {
    pub fn new(bindings: &'p BindingArena) -> Self {
        Self { bindings }
    }

    pub fn local(&self, binding: BindingId) -> &'p str {
        self.bindings.get(binding).name()
    }

    pub fn place(&self, place: &LoanPlace) -> String {
        place.named(self.bindings)
    }
}
