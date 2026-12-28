use super::body_builder::BodyBuilder;
use super::loan_rules::LoanRules;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{Type, TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedStructExpr};

pub trait ExpressionWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn end_let(&mut self, binder: &TypedBinder, begun: PointId, ended: PointId) {
        if !self.may_hold_a_borrow(&binder.ty) {
            self.end_statement(begun, ended);
        }
    }

    fn end_statement(&mut self, begun: PointId, ended: PointId) {
        let lender = self.builder().lender(ended);
        lender.receipts().end_statement(begun, ended);
    }

    fn may_hold_a_borrow(&self, ty: &Type) -> bool {
        let rules = self.rules();
        rules.ties().may_hide_a_borrow(ty) || rules.borrow_holding_types().include(ty)
    }

    fn place_root(&mut self, place: &'w TypedExpr, at: PointId) -> Walked {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place_root(owner, at),
            _ => self.expr(place, at),
        }
    }
}
