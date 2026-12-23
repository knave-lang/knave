use super::changed_holdings::ChangedHoldings;
use super::declared_parts::DeclaredPart;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::point_id::PointId;
use super::read_from::ReadFrom;
use super::stored_in::StoredIn;
use super::walked::Walked;
use crate::core::{BindingId, FieldLabel};
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

pub struct PartWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> PartWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn fields(
        &mut self,
        owner: BindingId,
        fields: &'w [(FieldLabel, TypedExpr)],
        at: PointId,
    ) -> Walked {
        let parts = self.walk.rules().shapes().parts();
        let stored = fields
            .iter()
            .filter_map(|(label, value)| Some((value, parts.of_field(owner, &label.name)?)));
        self.stored(stored, at)
    }

    pub fn payload(&mut self, variant: BindingId, payload: &'w [TypedExpr], at: PointId) -> Walked {
        let parts = self.walk.rules().shapes().parts().of_variant(variant);
        self.stored(payload.iter().zip(parts), at)
    }

    fn stored(
        &mut self,
        values: impl Iterator<Item = (&'w TypedExpr, DeclaredPart<'w>)>,
        at: PointId,
    ) -> Walked {
        values.fold(Walked::at(at), |stored, (value, part)| {
            let next = self.walk.expr(value, stored.end);
            let change = StoredIn {
                part,
                value: &value.ty,
            };
            let held = ChangedHoldings::new(next.held, self.walk.builder().changes()).by(change);
            Walked::holding(next.end, stored.held.merged(held))
        })
    }

    pub fn read_along(&mut self, path: &'w TypedExpr, root: Holdings) -> Holdings {
        match &path.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                let read = self.read_along(owner, root);
                self.read(path, read)
            }
            _ => root,
        }
    }

    pub fn read(&mut self, field: &'w TypedExpr, owner: Holdings) -> Holdings {
        let references = self.walk.rules().stored_references();
        match references.part_read_by(field) {
            Some(part) => {
                let change = ReadFrom {
                    part,
                    absent_references: references.absent_from(field),
                };
                ChangedHoldings::new(owner, self.walk.builder().changes()).by(change)
            }
            None => owner,
        }
    }
}
