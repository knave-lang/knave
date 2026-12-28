use super::bound_names::BoundNames;
use super::reread_borrow::RereadBorrow;
use super::unfollowed_borrow::UnfollowedBorrow;
use super::value_parts::ValueParts;
use crate::emit::owner_rules::OwnerRules;
use crate::types::TypedExpr;

#[derive(Clone, Copy)]
pub struct CertainNames<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> CertainNames<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn that_give_owners_to<'b>(
        self,
        value: &TypedExpr,
        names: BoundNames<'b, 'p>,
    ) -> Option<BoundNames<'b, 'p>> {
        match names {
            BoundNames::Parameter(_) if RereadBorrow::new(self.rules).is_within(value) => None,
            BoundNames::Local(_) | BoundNames::InBlock(_) if self.keep_each_temporary_of(value) => {
                Some(BoundNames::KeptWithEachTemporary)
            }
            _ => Some(names),
        }
    }

    fn keep_each_temporary_of(self, value: &TypedExpr) -> bool {
        let reread = RereadBorrow::new(self.rules);
        ValueParts::any_within(value, &|form| {
            UnfollowedBorrow::is_lost_in(form) || reread.is_passed_by(form)
        })
    }
}
