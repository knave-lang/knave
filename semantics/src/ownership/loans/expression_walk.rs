use super::access::Move;
use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::lambda_bodies::LambdaBodies;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr};

pub trait ExpressionWalk<'w>: LambdaBodies<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn unscoped(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn held_by_a_lost_borrow(&self) -> &Holdings;

    fn joined(&mut self, branches: Vec<Walked>) -> Walked {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = branches
            .into_iter()
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let held = held.into_iter().fold(Holdings::default(), Holdings::merged);
        Walked::holding(self.builder().join(&ends), held)
    }

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let rules = self.rules();
        let point = self.builder().join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| rules.moves(&value.ty)) {
            self.builder()
                .lender(point)
                .access(PlaceAccess::new(place, &Move, value.span));
        }
        Walked::holding(point, read.held)
    }
}
