use super::loan_rules::LoanRules;
use crate::types::{Type, TypedExpr};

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

    pub fn are_copied_by(&self, read: &TypedExpr) -> bool {
        let fields = self.rules.values().fields();
        let caution = self.rules.borrow_holding_types().caution();
        let is_lent = caution.lends_by_default() && !fields.copies_a_reference(read);
        fields.reads_through_a_stored_reference(read) && !is_lent
    }

    pub fn may_be_hidden_in(&self, ty: &Type) -> bool {
        self.rules
            .borrow_holding_types()
            .caution()
            .may_hide_a_borrow(ty)
    }
}
