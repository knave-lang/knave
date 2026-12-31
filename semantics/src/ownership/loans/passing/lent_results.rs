use rustc_hash::FxHashSet;

use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::lent_extent::LentExtent;
use crate::ownership::loans::loan_kind::MutableLoan;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::types::{ReturnedValues, TypedExpr};

#[derive(Default)]
pub struct LentResults {
    places: FxHashSet<*const TypedExpr>,
}

impl LentResults {
    pub fn lend_each_place_of(&mut self, argument: &TypedExpr) {
        let places = ReturnedValues::mutable_places_of(argument);
        (self.places).extend(places.into_iter().map(std::ptr::from_ref));
    }

    pub fn lending_of(&self, result: &TypedExpr) -> Option<Lending> {
        if !self.places.contains(&std::ptr::from_ref(result)) {
            return None;
        }
        let place = LoanPlace::of(result)?;
        Some(Lending::new(place, &MutableLoan, result.span).over(LentExtent::Referent))
    }
}
