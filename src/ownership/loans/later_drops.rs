use super::certain_borrow::CertainBorrow;
use super::loan_rules::LoanRules;
use super::matched_temporaries::MatchedTemporaries;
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
        self.run_no_destructor(outlived)
            || CertainBorrow::new(outlived.binder(), self.rules).leaves(outlived.body())
    }

    fn run_no_destructor(&self, outlived: &OutlivedBinder<'_>) -> bool {
        let borrow_holding = self.rules.borrow_holding_types();
        self.plain.is_plain(&outlived.binder().ty)
            && MatchedTemporaries::lent_to_the_name_of(outlived.matched(), borrow_holding)
                .into_iter()
                .all(|temporary| self.plain.is_plain(&temporary.ty))
    }
}
