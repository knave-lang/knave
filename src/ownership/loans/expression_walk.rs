use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let rules = self.rules();
        let point = self.builder().join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| rules.moves(&value.ty)) {
            self.builder().lender(point).move_out(place, value.span);
        }
        Walked::holding(point, read.held)
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.builder().join(&[read.end]);
        let lent = self.builder().lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }
}
