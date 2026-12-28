use super::drop_scopes::{DropScopes, LeftValue, ScopeForm};
use super::expression_walk::ExpressionWalk;
use super::moved_value::MovedValue;
use super::point_id::PointId;
use super::scope_notes::ScopeNote;
use super::walked::Walked;
use crate::types::{TypedBinder, TypedBlock, TypedBodyItem, TypedExpr};

pub struct BlockWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BlockWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let form = ScopeForm::of_block(block, self.walk.rules());
        self.scopes().enter(form);
        let walked = self.items(block, at);
        self.scopes().leave(&walked, block.tail().into());
        walked
    }

    pub fn items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let last = block.items.len().saturating_sub(1);
        (block.items.iter().enumerate()).fold(Walked::at(at), |walked, (position, item)| match item
        {
            TypedBodyItem::Let(binder, value) => self.bound(binder, value, walked.end),
            TypedBodyItem::Expr(value) if position == last => self.walk.expr(value, walked.end),
            TypedBodyItem::Expr(value) => self.statement(value, walked.end),
        })
    }

    fn statement(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        self.scopes().note(ScopeNote::Discarded(value));
        self.scopes().enter(ScopeForm::Statement);
        let walked = self.walk.expr(value, at);
        self.scopes().leave(&walked, LeftValue::Unused);
        walked
    }

    fn bound(&mut self, binder: &'w TypedBinder, value: &'w TypedExpr, at: PointId) -> Walked {
        for note in self.walk.rules().drops().notes_of_a_local(value) {
            self.scopes().note(note);
        }
        self.scopes().enter(ScopeForm::Binding);
        let read = self.walk.expr(value, at);
        let bound = MovedValue::new(value).after(read, self.walk);
        self.walk.builder().define(bound.end, binder, &bound.held);
        self.scopes().leave(&bound, LeftValue::Unused);
        self.scopes().declare(binder);
        Walked::at(bound.end)
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
