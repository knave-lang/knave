use super::expression_walk::ExpressionWalk;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::place_walk::PlaceWalk;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr};

pub struct BorrowWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BorrowWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(
        self,
        (kind, borrow): (ReferenceKind, &Type),
        inner: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let read = PlaceWalk::new(&mut *self.walk).walk(inner, at);
        let held = Walked::holding(
            read.end,
            if inner.ty == *borrow {
                read.held.reference()
            } else {
                read.held.borrowed()
            },
        );
        match LoanPlace::of(inner) {
            Some(place) => {
                let lending = Lending::new(place, <dyn LoanKind>::of(kind), inner.span);
                self.walk.lend_after(held, lending)
            }
            None => held,
        }
    }
}
