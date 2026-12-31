use super::expression_walk::ExpressionWalk;
use super::place_holdings::PlaceHoldings;
use super::point_id::PointId;
use crate::core::FieldLabel;
use crate::ownership::loan_slots::{
    AddedReference, FieldReads, SlotLinks, SlotMove, StoredParts, TracedPart,
};
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr};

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

    pub fn follows(value: &TypedExpr) -> bool {
        matches!(
            value.kind,
            TypedExprKind::Leaf(TypedLeaf::Local(_))
                | TypedExprKind::Struct(TypedStructExpr::Field(..))
                | TypedExprKind::Deref(_)
        )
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
            TypedExprKind::Deref(reference) => self.referent(reference, at),
            _ => {
                let walked = self.walk.expr(place, at);
                WalkedPlace {
                    end: walked.end,
                    held: PlaceHoldings::from(walked.held),
                }
            }
        }
    }

    pub fn referent(&mut self, reference: &'w TypedExpr, at: PointId) -> WalkedPlace {
        let walked = self.walk(reference, at);
        let place = walked.held.part(&SlotMove::STAY.into());
        let values = self.walk.rules().values();
        let stored = values.fields().stored_references(reference);
        let referent = (stored.into_iter().take(1)).fold(place, PlaceHoldings::referent);
        WalkedPlace {
            end: walked.end,
            held: match values.added_reference(reference) {
                AddedReference::ToACopy => referent.part(&SlotMove::BENEATH_THE_TOP.into()),
                _ => referent,
            },
        }
    }

    fn field(
        &self,
        owned: PlaceHoldings,
        read: &TypedExpr,
        (owner, label): (&TypedExpr, &FieldLabel),
    ) -> PlaceHoldings {
        if owned.root().is_empty() {
            return owned;
        }
        let fields = self.walk.rules().values().fields();
        let whole = StoredParts::behind_references(&owner.ty);
        let kept = self.walk.rules().kept_reads();
        let links = if kept.part_keeps_every_borrow(Self::part_read_by(read, fields), whole) {
            let field = TracedPart::FieldOf(&owner.ty, label);
            self.walk.rules().values().moves_of(field).read().clone()
        } else {
            SlotLinks::default()
        };
        (fields.stored_references(owner).into_iter())
            .fold(owned, PlaceHoldings::referent)
            .part(&links)
            .with(self.walk.rules().values().added_reference(read))
    }

    fn part_read_by<'e>(read: &'e TypedExpr, fields: &FieldReads<'_>) -> &'e Type {
        match &read.ty {
            Type::Ref(_, part) if fields.added_reference(read) == AddedReference::ToTheField => {
                part
            }
            part => part,
        }
    }
}
