use crate::ownership::loans::bound_local::BoundLocal;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scopes::drop_scopes::{DropScopes, LeftValue};
use crate::ownership::loans::scopes::scope_form::ScopeForm;
use crate::ownership::loans::scopes::scope_notes::ScopeNote;
use crate::ownership::loans::walked::Walked;
use crate::types::{TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda};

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
        self.scopes().leave(walked.exit(), block.tail().into());
        walked
    }

    pub fn items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let last = block.items.len().saturating_sub(1);
        (block.items.iter().enumerate()).fold(Walked::at(at), |walked, (position, item)| match item
        {
            TypedBodyItem::Let(binder, value) => self.bound(binder, value, walked.end),
            TypedBodyItem::Expr(value) if position == last => self.tail(value, walked.end),
            TypedBodyItem::Expr(value) => self.statement(value, walked.end),
        })
    }

    pub fn statement_or_items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        match block.items.as_slice() {
            [TypedBodyItem::Expr(only)] => self.tail_statement(only, at),
            _ => self.items(block, at),
        }
    }

    pub fn unlifted(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        self.scopes().enter(ScopeForm::Unlifted);
        let walked = self.walk.expr(value, at);
        self.scopes().leave(walked.exit(), LeftValue::Of(value));
        walked
    }

    fn tail(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        if Self::is_written_into_the_block(value) {
            self.unlifted(value, at)
        } else {
            self.tail_statement(value, at)
        }
    }

    fn is_written_into_the_block(value: &TypedExpr) -> bool {
        matches!(&value.kind, TypedExprKind::Call(callee, _)
            if TypedLambda::inlinable_literal(callee).is_some())
    }

    fn tail_statement(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        if self.scopes().notes().repeats_after(value) {
            self.unlifted(value, at)
        } else {
            self.walk.expr(value, at)
        }
    }

    fn statement(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        self.scopes().note(ScopeNote::Discarded(value));
        self.scopes().enter(ScopeForm::Statement);
        let walked = self.walk.expr(value, at);
        self.scopes().leave(walked.exit(), LeftValue::Unused);
        walked
    }

    fn bound(&mut self, binder: &'w TypedBinder, value: &'w TypedExpr, at: PointId) -> Walked {
        for note in self.walk.rules().drops().notes().of_a_let(value) {
            self.scopes().note(note);
        }
        self.scopes().enter(ScopeForm::Binding);
        let read = self.walk.expr(value, at);
        let moved = self.walk.moved_after(read, value);
        let held = BoundLocal::new(binder, value).holding(moved.held, self.walk.rules());
        self.walk.builder().define(moved.end, binder.into(), &held);
        let bound = Walked::at(moved.end);
        self.scopes().leave(bound.exit(), LeftValue::Unused);
        self.scopes().declare(binder);
        bound
    }

    fn scopes(&mut self) -> &mut DropScopes<'w> {
        self.walk.builder().scopes()
    }
}
