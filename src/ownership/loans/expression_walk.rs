use super::body_builder::BodyBuilder;
use super::loan_rules::LoanRules;
use super::opaque_results::OpaqueResults;
use super::point_id::PointId;
use super::value_target::ValueTarget;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr, TypedExprKind, TypedStructExpr};

pub trait ExpressionWalk<'w> {
    fn take(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn take_for(&mut self, target: ValueTarget<'w>, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn read_without_moving(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn walk_without_access(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, target: ValueTarget<'w>, at: PointId) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn opaque_results(&mut self) -> &mut OpaqueResults;

    fn place_root(&mut self, place: &'w TypedExpr, at: PointId) -> Walked {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place_root(owner, at),
            _ => self.walk_without_access(place, at),
        }
    }
}
