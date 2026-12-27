use super::certain_borrow::CertainBorrow;
use super::loan_rules::LoanRules;
use super::outlived_binder::OutlivedBinder;
use crate::types::owners::PlainDrop;

pub struct LaterDrops<'r> {
    plain: &'r PlainDrop<'r>,
    rules: &'r LoanRules<'r>,
}

impl<'r> LaterDrops<'r> {
    pub fn new(plain: &'r PlainDrop<'r>, rules: &'r LoanRules<'r>) -> Self {
        Self { plain, rules }
    }

    pub fn change_no_accepted_program(&self, outlived: &OutlivedBinder<'_>) -> bool {
        let binder = outlived.binder();
        self.plain.is_plain(&binder.ty)
            || CertainBorrow::new(binder, self.rules).leaves(outlived.body())
    }
}
