use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::possible_borrows::PossibleBorrows;
use super::walked::Walked;
use crate::types::{Type, TypedBinder, TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn end_let(&mut self, binder: &TypedBinder, begun: PointId, ended: PointId) {
        if !self.may_hold_a_borrow(&binder.ty) {
            self.end_statement(begun, ended);
        }
    }

    fn end_statement(&mut self, begun: PointId, ended: PointId) {
        self.builder().lender(ended).receipts().end_statement(begun);
    }

    fn may_hold_a_borrow(&self, ty: &Type) -> bool {
        PossibleBorrows::new(self.rules()).may_be_in(ty)
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let rules = self.rules();
        let point = self.builder().join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| rules.moves(&value.ty)) {
            self.builder().lender(point).move_out(place, value.span);
        }
        Walked::holding(point, read.held)
    }
}
