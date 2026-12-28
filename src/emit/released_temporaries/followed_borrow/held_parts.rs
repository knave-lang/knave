use super::FollowedBorrow;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::CarriedType;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct HeldParts<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> HeldParts<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn borrow_the_last(self, path: &[&TypedExpr]) -> bool {
        self.hold_after_starting_with(CarriedType::Free, path)
    }

    pub fn may_hold_a_borrow_of_the_last(self, path: &[&TypedExpr]) -> bool {
        self.hold_after_starting_with(CarriedType::Whole, path)
    }

    fn hold_after_starting_with(self, carried: CarriedType, path: &[&TypedExpr]) -> bool {
        let start = FollowedBorrow::carrying(carried, self.rules);
        !start.followed_from(0, path).into_carried().is_free()
    }
}
