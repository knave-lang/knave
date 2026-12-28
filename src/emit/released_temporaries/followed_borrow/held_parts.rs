use super::FollowedBorrow;
use crate::emit::owner_rules::OwnerRules;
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
        !FollowedBorrow::along(self.rules, path)
            .into_carried()
            .is_free()
    }
}
