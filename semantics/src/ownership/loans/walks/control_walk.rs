use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::match_walk::MatchWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scopes::drop_scopes::{DropScopes, LeftValue};
use crate::ownership::loans::scopes::scope_form::ScopeForm;
use crate::ownership::loans::walked::Walked;
use crate::types::{TypedControl, TypedExpr};

pub struct ControlWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> ControlWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, control: &'w TypedControl, at: PointId) -> Walked {
        match control {
            TypedControl::Block(block) => self.walk.block(block, at),
            TypedControl::If(condition, then, otherwise) => {
                let decided = self.alone(condition, at);
                let branches = [
                    self.alone(then, decided.end),
                    self.alone(otherwise, decided.end),
                ];
                Walked::joined(branches, self.walk.builder())
            }
            TypedControl::Match(matched) => MatchWalk::new(self.walk).walk(matched, at),
        }
    }

    fn alone(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        self.scopes().enter(ScopeForm::Operand);
        let walked = self.walk.expr(value, at);
        self.scopes().leave(walked.exit(), LeftValue::Of(value));
        walked
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
