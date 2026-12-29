use super::region_rules::RegionRules;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda};

pub(super) struct PropagatedErrors<'r> {
    rules: &'r dyn RegionRules,
}

impl<'r> PropagatedErrors<'r> {
    pub(super) fn new(rules: &'r dyn RegionRules) -> Self {
        Self { rules }
    }

    pub(super) fn borrowing_values_tried_in<'e>(
        &self,
        closure: &'e TypedLambda,
    ) -> Vec<&'e TypedExpr> {
        let mut tried = Vec::new();
        let returns_a_borrowing_error =
            (closure.body.tail()).is_some_and(|tail| self.error_carries_borrow(&tail.ty));
        if returns_a_borrowing_error {
            for expr in closure.body.expressions() {
                self.collect(expr, &mut tried);
            }
        }
        tried
    }

    fn collect<'e>(&self, expr: &'e TypedExpr, tried: &mut Vec<&'e TypedExpr>) {
        if let TypedExprKind::Try { value, .. } = &expr.kind
            && self.error_carries_borrow(&value.ty)
        {
            tried.push(value);
        }
        for child in expr.children() {
            self.collect(child, tried);
        }
    }

    fn error_carries_borrow(&self, result: &Type) -> bool {
        let enums = self.rules.program().declarations.types().enums();
        (enums.result_error(result)).is_some_and(|error| self.rules.carries_borrow(error))
    }
}
