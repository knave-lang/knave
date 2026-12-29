use super::drop_scopes::{DropScopes, LeftValue};
use super::expression_walk::ExpressionWalk;
use super::point_id::PointId;
use super::scope_form::ScopeForm;
use super::walked::Walked;
use crate::types::{PassedCall, TypedControl, TypedExpr, TypedExprKind};

pub struct OwnerPlacement<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> OwnerPlacement<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let Some(form) = self.scope_of_a_call(expr) else {
            return self.noted(expr, at);
        };
        self.scopes().enter(form);
        let walked = self.noted(expr, at);
        self.scopes().leave(&walked, LeftValue::Of(expr));
        walked
    }

    fn scope_of_a_call(&self, expr: &TypedExpr) -> Option<ScopeForm<'static>> {
        let TypedExprKind::Call(callee, arguments) = &expr.kind else {
            return None;
        };
        let call = PassedCall { callee, arguments };
        let calls = self.walk.rules().drops().calls();
        if self.holds_a_borrow(expr) && calls.are_bound_by(call) {
            Some(ScopeForm::BoundArguments)
        } else {
            (calls.are_moved_before(call)).then_some(ScopeForm::MovedArguments)
        }
    }

    fn noted(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        if self.may_need_owners(expr)
            && let Some(note) = self.walk.rules().drops().notes().of(expr)
        {
            self.scopes().note(note);
        }
        self.walk.unscoped(expr, at)
    }

    fn may_need_owners(&self, expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Call(..) | TypedExprKind::Control(TypedControl::Block(_))
        ) && self.holds_a_borrow(expr)
    }

    fn holds_a_borrow(&self, expr: &TypedExpr) -> bool {
        (self.walk.rules().borrow_holding_types()).include(&expr.ty)
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
