use super::expression_walk::ExpressionWalk;
use super::moved_value::MovedValue;
use super::point_id::PointId;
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
        block
            .items
            .iter()
            .fold(Walked::at(at), |walked, item| match item {
                TypedBodyItem::Let(binder, value) => self.bound(binder, value, walked.end),
                TypedBodyItem::Expr(value) => self.walk.expr(value, walked.end),
            })
    }

    fn bound(&mut self, binder: &'w TypedBinder, value: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.walk.expr(value, at);
        let bound = MovedValue::new(value).after(read, self.walk);
        self.walk.builder().define(bound.end, binder, &bound.held);
        Walked::at(bound.end)
    }
}
