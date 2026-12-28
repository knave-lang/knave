use super::extended_owner::ExtendedOwner;
use super::followed_borrow::FollowedBorrow;
use crate::emit::owner_rules::OwnerRules;
use crate::ownership::CarriedIterators;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct LastingDrops<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> LastingDrops<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn may_read_the_last(self, path: &[&TypedExpr]) -> bool {
        (1..path.len() - 1).any(|holder| {
            ExtendedOwner::new(self.rules).keeps_with_the_binding(&path[..=holder])
                && self.drop_of_the_first_may_read_the_last(&path[holder..])
        })
    }

    fn drop_of_the_first_may_read_the_last(self, path: &[&TypedExpr]) -> bool {
        let carried = FollowedBorrow::along(self.rules, path).into_carried();
        !carried.is_free()
            && (self.rules.held_borrows())
                .drop_may_read(&path[0].ty, CarriedIterators::of(&carried).drop())
    }
}
