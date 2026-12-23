use super::body_builder::BodyBuilder;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let moves = self.rules().moves(&value.ty);
        let point = self.builder().join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| moves) {
            self.builder().lender(point).move_out(place, value.span);
        }
        Walked::holding(point, read.held)
    }
}
