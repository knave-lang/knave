use super::access::Move;
use super::body_builder::BodyBuilder;
use super::call_rules::borrowed_views::BorrowedViews;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::loan_place::LoanPlace;
use super::pending::PendingPoints;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn unscoped(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn views(&mut self) -> &mut BorrowedViews<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn expr_beside(&mut self, held: &Holdings, expr: &'w TypedExpr, at: PointId) -> Walked {
        let walked = self.expr(expr, at);
        let pending = PendingPoints::through_a_later_part(at, walked.end);
        self.builder().locals().pending().hold(held, pending);
        walked
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let owned = self.rules().owned_types();
        let read = read.stepped(self.builder());
        if let Some(place) = LoanPlace::of(value).filter(|_| owned.move_when_read(&value.ty)) {
            let moved = PlaceAccess::new(place, &Move, value.span);
            self.builder().lender(read.end).access(moved);
        }
        read
    }
}
