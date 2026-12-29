use super::loan_rules::LoanRules;
use crate::types::Type;

pub struct PossibleBorrows<'r> {
    rules: &'r LoanRules<'r>,
}

impl<'r> PossibleBorrows<'r> {
    pub fn new(rules: &'r LoanRules<'r>) -> Self {
        Self { rules }
    }

    pub fn may_be_in(&self, ty: &Type) -> bool {
        self.may_be_hidden_in(ty) || self.rules.borrow_holding_types().include(ty)
    }

    pub fn may_be_hidden_in(&self, ty: &Type) -> bool {
        self.rules.caution().may_hide_a_borrow(ty)
    }
}
