use std::rc::Rc;

use super::body_builder::BodyBuilder;
use super::holdings::Holdings;
use super::item_roots::ItemRoots;
use super::loan_place::LoanPlace;
use super::loan_rules::LoanRules;
use super::named_closure::NamedClosure;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

pub trait ExpressionWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn roots_of_the_result(&self, lambda: &'w TypedLambda) -> Rc<ItemRoots>;

    fn name_closure(&mut self, named: NamedClosure<'w>);

    fn named_closure(&self, name: &TypedExpr) -> Option<&NamedClosure<'w>>;

    fn held_behind_names(&self, held: Holdings) -> Holdings;

    fn moved_after(&mut self, read: Walked, value: &'w TypedExpr) -> Walked {
        let point = self.builder().join(&[read.end]);
        if let Some(place) = LoanPlace::of(value).filter(|_| self.rules().moves(&value.ty)) {
            self.builder().lender(point).move_out(place, value.span);
        }
        Walked::holding(point, read.held)
    }

    fn place_root(&mut self, place: &'w TypedExpr, at: PointId) -> Walked {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place_root(owner, at),
            TypedExprKind::Deref(reference) => self.expr(reference, at),
            _ => self.expr(place, at),
        }
    }
}
