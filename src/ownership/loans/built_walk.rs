use super::built_value::BuiltValue;
use super::declared_parts::DeclaredParts;
use super::expression_walk::ExpressionWalk;
use super::outlived_borrows::OutlivedBorrows;
use super::point_id::PointId;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::types::{TypedExpr, TypedExprKind};

pub struct BuiltWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BuiltWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        match expr.kind {
            TypedExprKind::Try { .. } => self.tried(expr, at),
            _ => self.built(expr, at),
        }
    }

    fn tried(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let success = self.built(expr, at);
        let outlived = OutlivedBorrows::new(self.walk.rules());
        Walked::holding(success.end, outlived.kept_as(&expr.ty, success.held))
    }

    pub fn updated(
        &mut self,
        expr: &'w TypedExpr,
        update: &StructUpdate<'w>,
        at: PointId,
    ) -> Walked {
        let read = self.walk.expr(update.base(), at);
        let written = self.built(expr, read.end);
        if update.keeps_borrows_of_its_base(self.walk.rules()) {
            Walked::holding(written.end, read.held.merged(written.held))
        } else {
            written
        }
    }

    fn built(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let parts = BuiltValue::new(expr, DeclaredParts::from(self.walk.rules())).parts();
        (parts.iter()).fold(Walked::at(at), |walked, (part, moves)| {
            let next = self.walk.expr(part, walked.end);
            Walked::holding(next.end, walked.held.merged(next.held.moved(moves)))
        })
    }
}
