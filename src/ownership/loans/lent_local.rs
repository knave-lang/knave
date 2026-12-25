use super::loan_place::{LoanPlace, RootTie};
use super::loan_rules::LoanRules;
use crate::core::BindingId;
use crate::types::TypedBinder;

pub struct LentLocal {
    binding: BindingId,
    holds_a_borrow: bool,
}

impl LentLocal {
    pub fn of(binder: &TypedBinder, rules: &LoanRules<'_>) -> Self {
        Self {
            binding: binder.binding,
            holds_a_borrow: rules.borrow_holding_types().include(&binder.ty),
        }
    }

    pub fn drops_what_it_lends(&self, place: &LoanPlace) -> bool {
        self.lends(place) && !self.may_be_read_past_by(place)
    }

    pub fn lends(&self, place: &LoanPlace) -> bool {
        self.binding == place.root()
            && match place.tie() {
                RootTie::Outlives => false,
                RootTie::Lent | RootTie::Captured => true,
            }
    }

    pub fn may_be_read_past_by(&self, place: &LoanPlace) -> bool {
        self.holds_a_borrow && place.tie() == RootTie::Lent
    }
}
