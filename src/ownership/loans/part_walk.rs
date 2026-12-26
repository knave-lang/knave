use super::changed_holdings::ChangedHoldings;
use super::declared_parts::DeclaredPart;
use super::expression_walk::ExpressionWalk;
use super::field_references::FieldReferences;
use super::holdings::Holdings;
use super::left_by_update::LeftByUpdate;
use super::point_id::PointId;
use super::stored_in::StoredIn;
use super::stored_items::StoredItems;
use super::walked::Walked;
use crate::core::{BindingId, FieldLabel};
use crate::types::{Type, TypedExpr};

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
            .filter_map(|(label, value)| Some((value, parts.of_field(owner, label)?)));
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
            let items = self.read_later(value, next.held);
            let held = ChangedHoldings::new(items, self.walk.builder().changes()).by(change);
            Walked::holding(next.end, stored.held.merged(held))
        })
    }

    fn read_later(&mut self, value: &TypedExpr, held: Holdings) -> Holdings {
        if held == Holdings::default() {
            return held;
        }
        let program = self.walk.rules().shapes().program();
        match StoredItems::of(value, program) {
            Some(items) => ChangedHoldings::new(held, self.walk.builder().changes()).by(items),
            None => held,
        }
    }

    pub fn left_by_update(
        &mut self,
        base: &'w Type,
        replaced: &'w [(FieldLabel, TypedExpr)],
        held: Holdings,
    ) -> Holdings {
        let rules = self.walk.rules();
        let is_replaced = |field: &str| {
            replaced
                .iter()
                .any(|(label, _)| label.name.as_ref() == field)
        };
        let references = FieldReferences::new(rules.shapes().program());
        let parts = references
            .parts_holding_a_borrow(base, |ty| rules.borrow_holding_types().include(ty))
            .into_iter()
            .filter(|(field, _)| !is_replaced(field))
            .map(|(_, part)| part)
            .collect();
        ChangedHoldings::new(held, self.walk.builder().changes()).by(LeftByUpdate { parts })
    }
}
