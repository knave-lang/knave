use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::outlived_borrows::OutlivedBorrows;
use crate::types::{OpaqueTypes, TypedBinder, TypedExpr};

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
        OutlivedBorrows::new(rules).kept_as(&self.binder.ty, held)
    }

    fn is_written_with_its_type(&self, rules: &LoanRules<'_>) -> bool {
        let types = rules
            .values()
            .fields()
            .parts()
            .program()
            .declarations
            .types();
        (self.binder.with_written_type(self.value))
            .shows_its_type(OpaqueTypes::new(types.rust_types()))
    }
}
