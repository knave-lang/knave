use super::drop_scope::{ScopeLocal, ScopeStart};
use super::expression_walk::ExpressionWalk;
use super::item_sources::ItemSources;
use super::named_closure::NamedClosure;
use super::point_id::PointId;
use super::result_spans::ResultSpans;
use super::scope_end::{Yielding, YieldingForm};
use super::walked::Walked;
use crate::types::owners::{LiftedOwners, OwnerLifting};
use crate::types::{TypedBinder, TypedBlock, TypedBodyItem, TypedExpr};

pub struct BlockWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BlockWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn nested(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let value = self.items(block, at);
        let yielding = Yielding {
            tail: block.tail(),
            form: YieldingForm::Block,
        };
        (self.walk.builder().scopes()).end_yielding(start, value, yielding)
    }

    pub fn declaring(mut self, binders: &[&'w TypedBinder]) -> Self {
        for binder in binders {
            self.declare(binder);
        }
        self
    }

    pub fn arm(mut self, start: ScopeStart, block: &'w TypedBlock, at: PointId) -> Walked {
        let value = self.items(block, at);
        let yielding = Yielding {
            tail: block.tail(),
            form: YieldingForm::Branch,
        };
        (self.walk.builder().scopes()).end_yielding(start, value, yielding)
    }

    pub fn branch(self, value: &'w TypedExpr, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let walked = self.walk.expr(value, at);
        let yielding = Yielding {
            tail: Some(value),
            form: YieldingForm::Branch,
        };
        (self.walk.builder().scopes()).end_yielding(start, walked, yielding)
    }

    pub fn items(&mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        block
            .items
            .iter()
            .fold(Walked::at(at), |walked, item| match item {
                TypedBodyItem::Let(binder, value) => self.bound(binder, value, walked.end),
                TypedBodyItem::Expr(value) if Self::ends(block, value) => {
                    self.tail(value, walked.end)
                }
                TypedBodyItem::Expr(value) => self.statement(value, walked.end),
            })
    }

    fn ends(block: &TypedBlock, value: &TypedExpr) -> bool {
        (block.tail()).is_some_and(|tail| std::ptr::eq(tail, value))
    }

    fn bound(&mut self, binder: &'w TypedBinder, value: &'w TypedExpr, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let read = self.walk.expr(value, at);
        if let Some(lambda) = ItemSources::lambda_of(value, self.walk) {
            self.walk.name_closure(NamedClosure {
                binding: binder.binding,
                lambda,
                held: read.held.clone(),
            });
        }
        let bound = self.walk.moved_after(read, value);
        self.walk.builder().define(bound.end, binder, &bound.held);
        let end = self.binding_end(start, value, bound.end);
        let local = ScopeLocal::of(binder, self.walk.rules()).built_at(value.span);
        self.walk.builder().scopes().declare(local);
        Walked::at(end)
    }

    pub fn binding_end(&mut self, start: ScopeStart, value: &'w TypedExpr, at: PointId) -> PointId {
        let end = self.walk.builder().scopes().end(start, at);
        if self.ended_since(start) {
            let owners = OwnerLifting::from(self.walk.rules()).for_binding(value);
            self.keep(start, &owners);
        }
        end
    }

    fn statement(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let walked = self.walk.expr(value, at);
        let end = self.walk.builder().scopes().end(start, walked.end);
        if self.ended_since(start) {
            let owners = OwnerLifting::from(self.walk.rules()).for_statement(value);
            self.keep(start, &owners);
            self.discard(start, value);
        }
        Walked::at(end)
    }

    fn tail(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        let start = self.walk.builder().scopes().start();
        let walked = self.walk.expr(value, at);
        if self.ended_since(start) {
            let owners = OwnerLifting::from(self.walk.rules()).for_statement(value);
            self.keep(start, &owners);
        }
        walked
    }

    fn declare(&mut self, binder: &TypedBinder) {
        let local = ScopeLocal::of(binder, self.walk.rules());
        self.walk.builder().scopes().declare(local);
    }

    fn ended_since(&mut self, start: ScopeStart) -> bool {
        self.walk.builder().scopes().outlived().ends.len() > start.ends
    }

    fn keep(&mut self, start: ScopeStart, owners: &LiftedOwners<'_, 'w>) {
        let mut scopes = self.walk.builder().scopes();
        for end in &mut scopes.outlived().ends[start.ends..] {
            end.keep_lifted(owners);
        }
        for binder in owners.locals() {
            self.declare(binder);
        }
    }

    fn discard(&mut self, start: ScopeStart, value: &TypedExpr) {
        let results = ResultSpans::of(value);
        let mut scopes = self.walk.builder().scopes();
        for end in &mut scopes.outlived().ends[start.ends..] {
            end.yielded
                .take_if(|yielded| results.contain(yielded.written_at));
        }
    }
}
