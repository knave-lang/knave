use super::expression_walk::ExpressionWalk;
use super::place_holdings::PlaceHoldings;
use super::point_id::PointId;
use crate::core::{FieldLabel, ReferenceKind};
use crate::ownership::loan_slots::{AddedReference, FieldReads, SlotLinks, SlotMove, StoredParts};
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
            TypedExprKind::Deref(reference) => {
                let coerced = self.walk.rules().kept_reads().layers_coerced_away(place);
                self.referent(reference, 1 + coerced, at)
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

    pub fn referent(
        &mut self,
        reference: &'w TypedExpr,
        layers: usize,
        at: PointId,
    ) -> WalkedPlace {
        let walked = self.walk(reference, at);
        let crossed = self.references_stored_within(reference, layers);
        let place = walked.held.part(&SlotMove::STAY.into());
        WalkedPlace {
            end: walked.end,
            held: crossed.fold(place, PlaceHoldings::referent),
        }
    }

    fn references_stored_within(
        &self,
        reference: &TypedExpr,
        layers: usize,
    ) -> impl Iterator<Item = ReferenceKind> + use<> {
        let stored = self.walk.rules().fields().stored_references(reference);
        let added = reference.ty.depth_of_references_and_muts() - stored.len();
        (stored.into_iter()).take(layers.saturating_sub(added))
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
        let whole = StoredParts::behind_references(&owner.ty);
        let kept = self.walk.rules().kept_reads();
        let links = if kept.part_keeps_every_borrow(Self::part_read_by(read, fields), whole) {
            fields.field_moves(&owner.ty, label).read().clone()
        } else {
            SlotLinks::default()
        };
        (fields.stored_references(owner).into_iter())
            .fold(owned, PlaceHoldings::referent)
            .part(&links)
            .with(fields.added_reference(read))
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
