use super::loan_rules::LoanRules;
use crate::types::{PassedCall, Type, TypedBlock, TypedExpr};

pub struct LostBorrows<'c> {
    rules: &'c LoanRules<'c>,
}

impl<'c> LostBorrows<'c> {
    pub fn new(rules: &'c LoanRules<'c>) -> Self {
        Self { rules }
    }

    pub fn may_happen_in(&self, body: &TypedBlock) -> bool {
        body.expressions().any(|expr| self.may_happen_at(expr))
    }

    fn may_happen_at(&self, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| self.may_happen_through(call))
            || (expr.children().into_iter()).any(|child| self.may_happen_at(child))
    }

    fn may_happen_through(&self, call: PassedCall<'_>) -> bool {
        let Type::Function(_, parameters, result) = &call.callee.ty else {
            return true;
        };
        let holding = self.rules.borrow_holding_types();
        holding.include(result)
            && (parameters.iter().enumerate())
                .filter(|(_, parameter)| holding.include(parameter))
                .any(|(position, _)| !self.is_followed(call, position))
    }

    fn is_followed(&self, call: PassedCall<'_>, position: usize) -> bool {
        let ties = self.rules.ties();
        ties.kept_by_the_result_of(call.callee)
            .includes_argument(position)
            || (ties.of(call)).is_some_and(|ties| ties.tie_at(position).is_some())
    }
}
