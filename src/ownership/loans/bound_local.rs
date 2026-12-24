use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use crate::types::{Type, TypedBinder, TypedExpr};

pub struct BoundLocal<'w> {
    binder: &'w TypedBinder,
    value: &'w TypedExpr,
}

impl<'w> BoundLocal<'w> {
    pub fn new(binder: &'w TypedBinder, value: &'w TypedExpr) -> Self {
        Self { binder, value }
    }

    pub fn holding(&self, held: Holdings, rules: &LoanRules<'_>) -> Holdings {
        if held.is_empty()
            || !Self::nests_a_borrow(&self.binder.ty, rules)
            || !self.is_written_with_its_type(rules)
        {
            return held;
        }
        let slots = rules.fields().parts().slots();
        held.moved(&slots.written_out(&self.binder.ty))
    }

    fn nests_a_borrow(ty: &Type, rules: &LoanRules<'_>) -> bool {
        match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => {
                rules.borrow_holding_types().include(referent)
            }
            Type::Named(_, arguments) => {
                (arguments.iter()).any(|argument| Self::nests_a_borrow(argument, rules))
            }
            _ => false,
        }
    }

    fn is_written_with_its_type(&self, rules: &LoanRules<'_>) -> bool {
        let program = rules.fields().parts().program();
        (self.binder.with_written_type(self.value))
            .shows_its_type(program.declarations.types().rust_types())
    }
}
