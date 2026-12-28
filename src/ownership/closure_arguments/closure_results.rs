use super::let_values::LetValues;
use super::returned_borrows::ReturnedBorrows;
use crate::core::BindingId;
use crate::ownership::loans::{BodyWalk, HeldValue, LoanRules};
use crate::types::{TypedExpr, TypedExprKind};

pub struct ClosureResults<'w> {
    rules: &'w LoanRules<'w>,
    lets: &'w LetValues<'w>,
}

impl<'w> ClosureResults<'w> {
    pub fn new(rules: &'w LoanRules<'w>, lets: &'w LetValues<'w>) -> Self {
        Self { rules, lets }
    }

    pub fn returned(&self, closure: &'w TypedExpr) -> ReturnedBorrows<'w> {
        match &closure.kind {
            TypedExprKind::Fn(lambda) => {
                ReturnedBorrows::from(BodyWalk::new(self.rules).walk(lambda))
            }
            TypedExprKind::Control(control) => (control.results().into_iter())
                .map(|tail| self.returned(tail))
                .fold(ReturnedBorrows::default(), ReturnedBorrows::merged),
            _ => (self
                .rules
                .traced()
                .ties
                .kept_by_the_result_of(closure)
                .traced_closures()
                .iter())
            .map(|local| self.returned_by_local(*local))
            .fold(ReturnedBorrows::default(), ReturnedBorrows::merged),
        }
    }

    pub fn returned_by_local(&self, closure: BindingId) -> ReturnedBorrows<'w> {
        match self.lets.value(closure) {
            Some(value) => self.returned(value),
            None => ReturnedBorrows::from(HeldValue::of(closure)),
        }
    }
}
