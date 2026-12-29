use super::body_builder::BodyBuilder;
use super::fill::Fill;
use super::holdings::Holdings;
use super::loan_rules::LoanRules;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedStructExpr};

pub trait ExpressionWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn bind(&mut self, at: PointId, binder: &'w TypedBinder, held: &Holdings) {
        self.builder().define(at, binder, held);
        if self
            .rules()
            .types()
            .destructor_reads
            .follow_the_scope_of(binder)
        {
            let events = &mut self.builder().records().events;
            events.record_fill(Fill::whole(binder.binding, at, held.clone()));
        }
    }

    fn taken(&mut self, value: &'w TypedExpr, at: PointId) -> Walked;

    fn kept_of(&mut self, expr: &'w TypedExpr, walked: Walked) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn place_root(&mut self, place: &'w TypedExpr, at: PointId) -> Walked {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place_root(owner, at),
            _ => self.expr(place, at),
        }
    }
}
