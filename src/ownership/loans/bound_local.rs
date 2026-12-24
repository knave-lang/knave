use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use crate::types::{TypedBinder, TypedExpr};

pub struct BoundLocal<'w> {
    binder: &'w TypedBinder,
    value: &'w TypedExpr,
}

impl<'w> BoundLocal<'w> {
    pub fn new(binder: &'w TypedBinder, value: &'w TypedExpr) -> Self {
        Self { binder, value }
    }

    pub fn holding(&self, held: Holdings, rules: &LoanRules<'_>) -> Holdings {
        if held.is_empty() || !self.is_written_with_its_type(rules) {
            return held;
        }
        held.moved(&OutlivedBorrows::new(rules).links_in(&self.binder.ty))
    }

    fn is_written_with_its_type(&self, rules: &LoanRules<'_>) -> bool {
        let program = rules.fields().parts().program();
        (self.binder.with_written_type(self.value))
            .shows_its_type(program.declarations.types().rust_types())
    }
}
