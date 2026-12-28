use super::expression_walk::ExpressionWalk;
use super::loan_place::LoanPlace;
use super::walked::Walked;
use crate::types::TypedExpr;

pub struct MovedValue<'w> {
    value: &'w TypedExpr,
}

impl<'w> MovedValue<'w> {
    pub fn new(value: &'w TypedExpr) -> Self {
        Self { value }
    }

    pub fn after(&self, read: Walked, walk: &mut dyn ExpressionWalk<'w>) -> Walked {
        let point = walk.builder().join(&[read.end]);
        let moves = walk.rules().moves(&self.value.ty);
        if let Some(place) = LoanPlace::of(self.value).filter(|_| moves) {
            walk.builder()
                .lender(point)
                .move_out(place, self.value.span);
        }
        Walked::holding(point, read.held)
    }
}
