use super::expression_walk::ExpressionWalk;
use super::moved_value::MovedValue;
use super::point_id::PointId;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::types::TypedExpr;

pub struct UpdateWalk<'c, W> {
    walk: &'c mut W,
}

impl<'c, W> UpdateWalk<'c, W> {
    pub fn new(walk: &'c mut W) -> Self {
        Self { walk }
    }

    pub fn of_struct<'w>(self, update: &StructUpdate<'w>, at: PointId) -> Walked
    where
        W: ExpressionWalk<'w>,
    {
        let read = self.walk.expr(update.base(), at);
        let written = self.walk.sequence(update.written(), read.end);
        if update.keeps_borrows_of_its_base(self.walk.rules()) {
            Walked::holding(written.end, read.held.merged(written.held))
        } else {
            written
        }
    }

    pub fn of_collection<'w>(
        self,
        collection: &'w TypedExpr,
        written: impl Iterator<Item = &'w TypedExpr>,
        at: PointId,
    ) -> Walked
    where
        W: ExpressionWalk<'w>,
    {
        let read = self.walk.expr(collection, at);
        let moved = MovedValue::new(collection).after(read, self.walk);
        let written = self.walk.sequence(written, moved.end);
        Walked::holding(written.end, moved.held.merged(written.held))
    }
}
