use super::followed_borrow::HeldParts;
use super::update_block::UpdateBlock;
use super::value_parts::ValueParts;
use crate::emit::owner_rules::OwnerRules;
use crate::types::owners::{LendingExpression, TemporaryScope};
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy)]
pub struct UnfollowedBorrow<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> UnfollowedBorrow<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn may_be_held_by(self, value: &TypedExpr) -> bool {
        self.may_come_from_within(&mut vec![value])
    }

    fn may_come_from_within(self, path: &mut Vec<&TypedExpr>) -> bool {
        let form = path[path.len() - 1];
        Self::is_lost_in(form) && self.reaches_the_value(path)
            || ValueParts::of(form).any(|part| {
                path.push(part);
                let is_found = self.may_come_from_within(path);
                path.pop();
                is_found
            })
    }

    pub fn is_lost_in(form: &TypedExpr) -> bool {
        !Self::is_followed(form) && ValueParts::of(form).any(Self::lends_a_temporary)
    }

    fn lends_a_temporary(part: &TypedExpr) -> bool {
        let lending = LendingExpression::new(part);
        lending.borrowed_temporary().is_some() || lending.may_lend()
    }

    fn is_followed(form: &TypedExpr) -> bool {
        matches!(form.kind, TypedExprKind::Fn(_))
            || Self::has_a_loan(form)
            || UpdateBlock::is_written_for(form)
    }

    fn has_a_loan(form: &TypedExpr) -> bool {
        let mut has_one = false;
        LendingExpression::new(form).for_each_loan(TemporaryScope::Statement, |_| has_one = true);
        has_one
    }

    fn reaches_the_value(self, path: &[&TypedExpr]) -> bool {
        let mut holders = vec![0];
        for position in 1..path.len() {
            if (holders.iter()).any(|holder| self.holds_the_last(&path[*holder..=position])) {
                holders.push(position);
            }
        }
        let parts = HeldParts::new(self.rules);
        (holders.into_iter()).any(|holder| parts.may_hold_a_borrow_of_the_last(&path[holder..]))
    }

    fn holds_the_last(self, path: &[&TypedExpr]) -> bool {
        HeldParts::new(self.rules).borrow_the_last(path) || Self::is_a_step_out_of_reach(path)
    }

    fn is_a_step_out_of_reach(path: &[&TypedExpr]) -> bool {
        matches!(path, [form, _] if !Self::is_followed(form))
    }
}
