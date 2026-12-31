use super::body_builder::BodyBuilder;
use super::drops::Fill;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBinder, TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn kept_of(&mut self, expr: &'w TypedExpr, walked: Walked) -> Walked;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn bind(&mut self, at: PointId, binder: &'w TypedBinder, held: &Holdings) {
        self.builder().define(at, binder.into(), held);
        let reads = &self.rules().types().destructor_reads;
        if reads.follow_the_scope_of(binder) {
            let read = reads.slots_of(&binder.ty);
            let fill = Fill::whole(binder.binding, at, (held.clone(), read));
            self.builder().exits().drops.record_fill(fill);
        }
    }

    fn taken(&mut self, value: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.expr(value, at);
        match self.place_moved_out_of(value) {
            Some(place) => self.moved_out((place, value), read),
            None => read,
        }
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        match self.place_moved_out_of(value) {
            Some(place) => self.moved_out((place, value), read),
            None => read.stepped(self.builder()),
        }
    }

    fn place_moved_out_of(&self, value: &TypedExpr) -> Option<LoanPlace> {
        LoanPlace::of(value).filter(|_| self.rules().owned_types().move_when_read(&value.ty))
    }

    fn moved_out(&mut self, (place, value): (LoanPlace, &TypedExpr), read: Walked) -> Walked {
        let read = read.stepped(self.builder());
        self.builder().lender(read.end).move_out(place, value.span);
        read
    }
}
