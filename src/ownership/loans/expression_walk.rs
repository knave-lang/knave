use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::point_range::PointRange;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn expr_beside(&mut self, held: &Holdings, expr: &'w TypedExpr, at: PointId) -> Walked {
        let walked = self.expr(expr, at);
        let pending = PointRange::new(at, walked.end).after_its_first_point();
        self.builder().locals().pending().hold(held, pending);
        walked
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let owned = self.rules().owned_types();
        let read = Walked::joined([read], self.builder());
        if let Some(place) = LoanPlace::of(value).filter(|_| owned.move_when_read(&value.ty)) {
            self.builder().lender(read.end).move_out(place, value.span);
        }
        read
    }
}
