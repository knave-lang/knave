use super::borrow_reach::BorrowReach;
use super::known_functions::KnownFunctions;
use super::lending_closures::LendingClosures;
use super::storing_types::StoringTypes;
use super::traced_uses::TracedUses;
use crate::types::{
    ArgumentChange, Parameterized, PassedCall, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct EscapingBorrows<'r> {
    captures: &'r BorrowReach<'r>,
    storing: StoringTypes<'r>,
    traced: TracedUses<'r>,
}

impl<'r> EscapingBorrows<'r> {
    pub(super) fn new(
        known: &'r KnownFunctions<'r>,
        lending: &'r LendingClosures,
        captures: &'r BorrowReach<'r>,
    ) -> Self {
        Self {
            captures,
            storing: StoringTypes::new(captures.rules()),
            traced: TracedUses::new(known, lending, captures),
        }
    }

    pub(super) fn may_leave(&self, closure: &TypedLambda) -> bool {
        closure
            .body
            .expressions()
            .any(|expr| self.escapes_in(expr, closure))
    }

    fn escapes_in(&self, expr: &TypedExpr, closure: &TypedLambda) -> bool {
        !self.traced.include(expr, closure)
            || self.names_a_local_store(expr, closure)
            || PassedCall::of(expr).is_some_and(|call| self.stores_outside(&call, closure))
            || expr
                .children()
                .into_iter()
                .any(|child| self.escapes_in(child, closure))
    }

    fn names_a_local_store(&self, expr: &TypedExpr, closure: &TypedLambda) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = expr.kind else {
            return false;
        };
        let is_parameter = closure.parameter_bindings().any(|param| param == local);
        !is_parameter && !self.captures.is_the_source(local) && self.storing.include(&expr.ty)
    }

    fn stores_outside(&self, call: &PassedCall, closure: &TypedLambda) -> bool {
        call.arguments.iter().enumerate().any(|(target, argument)| {
            self.storing.may_receive_a_borrow(target, call)
                && ArgumentChange::of(argument)
                    .is_some_and(|changed| self.is_outside(&changed, closure))
        })
    }

    fn is_outside(&self, changed: &ArgumentChange, closure: &TypedLambda) -> bool {
        changed.root().is_none_or(|root| {
            self.captures.may_hold_the_source(root)
                || (closure.params.iter())
                    .any(|param| param.binding == root && self.storing.include(&param.ty))
        })
    }
}
