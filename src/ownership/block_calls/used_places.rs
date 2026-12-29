use crate::ownership::loans::LoanPlace;
use crate::ownership::moved_values::MovedValues;
use crate::ownership::subtree::Subtree;
use crate::types::TypedExpr;

pub(super) struct UsedPlaces<'e> {
    value: &'e TypedExpr,
}

impl<'e> UsedPlaces<'e> {
    pub(super) fn of(value: &'e TypedExpr) -> Self {
        Self { value }
    }

    pub(super) fn overlap(&self, place: &LoanPlace) -> bool {
        self.value.mentions_local(place.root()) && self.places().any(|used| used.overlaps(place))
    }

    pub(super) fn are_moved_in(&self, moved: &MovedValues) -> bool {
        self.places().any(|used| {
            moved
                .site_overlapping(used.root(), used.field_names())
                .is_some()
        })
    }

    fn places(&self) -> impl Iterator<Item = LoanPlace> {
        Subtree::reached(self.value, Self::children_outside_a_place)
            .into_iter()
            .filter_map(LoanPlace::of)
    }

    fn children_outside_a_place(expr: &TypedExpr) -> Vec<&TypedExpr> {
        match expr.place_root() {
            Some(_) => Vec::new(),
            None => expr.children(),
        }
    }
}
