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
        let is_moved = self.rules().owned_types().move_when_read(&value.ty);
        if LoanPlace::of(value).is_some() && is_moved {
            self.moved_after(read, value)
        } else {
            read
        }
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let owned = self.rules().owned_types();
        let read = read.stepped(self.builder());
        if let Some(place) = LoanPlace::of(value).filter(|_| owned.move_when_read(&value.ty)) {
            self.builder().lender(read.end).move_out(place, value.span);
        }
        read
    }
}
