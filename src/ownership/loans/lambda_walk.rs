use super::block_walk::BlockWalk;
use super::expression_walk::ExpressionWalk;
use super::point_id::PointId;
use super::scope_form::ScopeForm;
use super::scope_notes::ScopeNote;
use super::walked::Walked;
use crate::core::BindingId;
use crate::types::{TailCalls, TypedLambda};

pub struct LambdaWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
    lambda: &'w TypedLambda,
}

impl<'c, 'w> LambdaWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>, lambda: &'w TypedLambda) -> Self {
        Self { walk, lambda }
    }

    pub fn function(mut self, function: BindingId) -> Walked {
        self.enter(Some(function));
        BlockWalk::new(self.walk).items(&self.lambda.body, PointId::ENTRY)
    }

    pub fn closure(mut self) -> Walked {
        self.enter(None);
        BlockWalk::new(self.walk).statement_or_items(&self.lambda.body, PointId::ENTRY)
    }

    fn enter(&mut self, function: Option<BindingId>) {
        let body = &self.lambda.body;
        let form = ScopeForm::of_block(body, self.walk.rules());
        let scopes = self.walk.builder().scopes();
        if TailCalls::of(function, self.lambda).repeat() {
            scopes.note(ScopeNote::Repeated(body));
        }
        scopes.enter(form);
    }
}
