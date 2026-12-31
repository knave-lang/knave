use super::block_scope::BlockScope;
use crate::core::BindingId;
use crate::ownership::loans::bound_local::BoundLocal;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::walked::Walked;
use crate::types::owners::KeptLocals;
use crate::types::{TypedBinder, TypedBlock, TypedBodyItem, TypedExpr};

pub struct ScopeWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> ScopeWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn block(mut self, block: &'w TypedBlock, at: PointId) -> Walked {
        let scope = self.scope(block, at);
        self.ended(scope.walked, &scope.dropped)
    }

    fn scope(&mut self, block: &'w TypedBlock, at: PointId) -> BlockScope<'w> {
        (self.walk.builder().exits().arms).discard_leading_values(block);
        let mut scope = BlockScope::starting(at);
        for item in &block.items {
            scope.walked = match item {
                TypedBodyItem::Let(binder, value) => {
                    let bound = self.let_value(binder, value, scope.walked.end);
                    Walked::at(self.bound((binder, value), bound, &mut scope.dropped))
                }
                TypedBodyItem::Expr(value) => self.walk.taken(value, scope.walked.end),
            };
        }
        scope
    }

    fn bound(
        &mut self,
        (binder, value): (&'w TypedBinder, &'w TypedExpr),
        bound: BlockScope<'w>,
        dropped: &mut Vec<&'w TypedBinder>,
    ) -> PointId {
        let end = self.walk.builder().join(&[bound.walked.end]);
        let held = BoundLocal::new(binder, value).holding(bound.walked.held, self.walk.rules());
        self.walk.bind(end, binder, &held);
        if (self.walk.rules().types().destructor_reads).follow_the_scope_of(binder) {
            (self.walk.builder().exits().drops.open).open(binder.binding);
            dropped.push(binder);
        }
        dropped.extend(bound.dropped);
        end
    }

    fn let_value(
        &mut self,
        binder: &'w TypedBinder,
        value: &'w TypedExpr,
        at: PointId,
    ) -> BlockScope<'w> {
        let reads = &self.walk.rules().types().destructor_reads;
        if let Some(kept) = reads.locals_kept_by(value) {
            return self.kept_scope(value, &kept, at);
        }
        let walked = if reads.binds(binder) {
            self.walk.taken(value, at)
        } else {
            self.walk.expr(value, at)
        };
        BlockScope::starting(at).at(walked)
    }

    fn kept_scope(
        &mut self,
        value: &'w TypedExpr,
        kept: &KeptLocals<'w>,
        at: PointId,
    ) -> BlockScope<'w> {
        let scope = self.scope(kept.block(), at);
        let (kept, ended): (Vec<_>, Vec<_>) =
            (scope.dropped.into_iter()).partition(|binder| kept.outlive_the_block(binder.binding));
        let walked = self.ended(scope.walked, &ended);
        BlockScope {
            walked: self.walk.kept_of(value, walked),
            dropped: kept,
        }
    }

    pub fn open(&mut self, binders: &[&'w TypedBinder]) {
        let opened = self.followed(binders);
        let open = &mut self.walk.builder().exits().drops.open;
        for value in opened {
            open.open(value);
        }
    }

    pub fn ended(&mut self, scope: Walked, binders: &[&'w TypedBinder]) -> Walked {
        let dropped = self.followed(binders);
        if dropped.is_empty() {
            return scope;
        }
        let end = self.walk.builder().join(&[scope.end]);
        let drops = &mut self.walk.builder().exits().drops;
        for value in dropped {
            drops.end_scope(value, end);
        }
        Walked::holding(end, scope.held)
    }

    fn followed(&self, binders: &[&'w TypedBinder]) -> Vec<BindingId> {
        let reads = &self.walk.rules().types().destructor_reads;
        (binders.iter())
            .filter(|binder| reads.follow_the_scope_of(binder))
            .map(|binder| binder.binding)
            .collect()
    }
}
