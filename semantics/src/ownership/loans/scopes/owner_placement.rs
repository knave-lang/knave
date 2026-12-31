use super::drop_scopes::{DropScopes, LeftValue};
use super::scope_form::ScopeForm;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::walked::Walked;
use crate::types::{PassedCall, TypedArgument, TypedControl, TypedExpr, TypedExprKind};

pub struct OwnerPlacement<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> OwnerPlacement<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let set_aside = self.arguments_set_aside_by(expr);
        if set_aside.is_empty() {
            return self.noted(expr, at);
        }
        self.scopes().enter(ScopeForm::BlockOfArguments);
        self.note_owners_of(set_aside);
        let walked = self.noted(expr, at);
        self.scopes().leave(walked.exit(), LeftValue::Of(expr));
        walked
    }

    fn arguments_set_aside_by(&self, expr: &'w TypedExpr) -> Vec<&'w TypedArgument> {
        let TypedExprKind::Call(callee, arguments) = &expr.kind else {
            return Vec::new();
        };
        let calls = self.walk.rules().drops().calls();
        calls.set_aside_before(PassedCall { callee, arguments })
    }

    fn note_owners_of(&mut self, arguments: Vec<&'w TypedArgument>) {
        let notes = self.walk.rules().drops().notes();
        for note in (arguments.into_iter()).flat_map(|argument| notes.of_a_let(&argument.value)) {
            self.walk.builder().scopes().note(note);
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
