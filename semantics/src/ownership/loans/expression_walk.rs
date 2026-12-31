use super::access::Borrowing;
use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::pending::PendingPoints;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::waiting::RehearsedCalls;
use super::walked::Walked;
use crate::source::Span;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn walk_without_copying(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn lend_results_of(&mut self, argument: &'w TypedExpr);

    fn rehearsed_calls(&mut self) -> &mut RehearsedCalls;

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
            self.builder().lender(read.end).move_out(place, value.span);
        }
        read
    }

    fn read_after(&mut self, read: Walked, place: LoanPlace, span: Span) -> Walked {
        let read = read.stepped(self.builder());
        let borrowing = PlaceAccess::new(place, &Borrowing, span);
        self.builder().lender(read.end).access(borrowing);
        read
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let read = read.stepped(self.builder());
        let lent = self.builder().lender(read.end).lend(lending);
        Walked::holding(read.end, read.held.merged(lent))
    }
}
