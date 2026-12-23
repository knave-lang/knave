use super::expression_walk::ExpressionWalk;
use super::place_holdings::PlaceHoldings;
use super::point_id::PointId;
use crate::core::FieldLabel;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct PlaceWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

pub struct WalkedPlace {
    pub end: PointId,
    pub held: PlaceHoldings,
}

impl<'c, 'w> PlaceWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn walk(&mut self, place: &'w TypedExpr, at: PointId) -> WalkedPlace {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let walked = self.walk(owner, at);
                WalkedPlace {
                    end: walked.end,
                    held: self.field(walked.held, place, (owner, label)),
                }
            }
            _ => {
                let walked = self.walk.expr(place, at);
                WalkedPlace {
                    end: walked.end,
                    held: PlaceHoldings::from(walked.held),
                }
            }
        }
    }

    fn field(
        &self,
        owned: PlaceHoldings,
        read: &TypedExpr,
        (owner, label): (&TypedExpr, &FieldLabel),
    ) -> PlaceHoldings {
        if owned.is_empty() {
            return owned;
        }
        let fields = self.walk.rules().fields();
        let held = (0..fields.stored_references(owner))
            .fold(owned, |held, _| held.referent())
            .part(&fields.field_links(&owner.ty, &label.name).reversed());
        if fields.borrows_its_field(read) {
            held.borrowed_when_read()
        } else {
            held
        }
    }
}
