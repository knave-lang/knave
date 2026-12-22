use super::region_rules::RegionRules;
use super::storing_types::StoringTypes;
use super::user_rust::UserRust;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind};

pub(super) struct UntracedStores<'r> {
    rules: &'r dyn RegionRules,
    storing: StoringTypes<'r>,
}

impl<'r> UntracedStores<'r> {
    pub(super) fn new(rules: &'r dyn RegionRules) -> Self {
        Self {
            rules,
            storing: StoringTypes::new(rules),
        }
    }

    pub(super) fn may_happen_in(&self, expr: &TypedExpr) -> bool {
        self.computes_a_store(expr)
            || (self.takes_a_borrow(expr) && self.user_rust().defines_template(expr))
            || PassedCall::of(expr).is_some_and(|call| {
                self.passes_a_borrow_to_user_rust(&call)
                    || self.runs_a_written_template(expr, &call)
            })
    }

    fn runs_a_written_template(&self, expr: &TypedExpr, call: &PassedCall) -> bool {
        let user_rust = self.user_rust();
        let is_called = self.takes_a_borrow(call.callee)
            && user_rust.writes_called_template(call.callee, expr.span);
        is_called
            || (call.arguments.iter()).any(|argument| {
                self.takes_a_borrow(&argument.value) && user_rust.writes_template(&argument.value)
            })
    }

    fn takes_a_borrow(&self, function: &TypedExpr) -> bool {
        matches!(&function.ty, Type::Function(_, parameters, _)
            if parameters.iter().any(|parameter| self.storing.may_keep_a_borrow(parameter)))
    }

    fn computes_a_store(&self, expr: &TypedExpr) -> bool {
        !Self::names_a_place(expr) && self.storing.include(&expr.ty)
    }

    fn names_a_place(expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Borrow(_, place) => place.is_place(),
            _ => expr.is_place(),
        }
    }

    fn passes_a_borrow_to_user_rust(&self, call: &PassedCall) -> bool {
        let values = || call.arguments.iter().map(|argument| &argument.value.ty);
        values().any(|ty| self.storing.include_user_rust(ty))
            && values()
                .filter(|ty| self.storing.may_keep_a_borrow(ty))
                .count()
                > 1
    }

    fn user_rust(&self) -> UserRust<'_> {
        UserRust::of(self.rules.program())
    }
}
