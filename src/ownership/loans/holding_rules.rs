use super::argument_rules::ArgumentRules;
use super::borrowed_copies::BorrowedCopies;
use super::borrowed_value::BorrowedValue;
use super::called_holdings::CalledHoldings;
use super::expression_walk::ExpressionWalk;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::matched_value::MatchedValue;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBinder, TypedExpr, TypedPattern};

pub trait HoldingRules {
    fn borrowed<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        borrowed: BorrowedValue<'w>,
        at: PointId,
    ) -> Walked;

    fn dereferenced(
        &self,
        reference: &TypedExpr,
        copies: &BorrowedCopies<'_>,
        held: Holdings,
    ) -> Holdings {
        copies.dereferenced(reference, held)
    }

    fn field_read<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        read: &'w TypedExpr,
        at: PointId,
    ) -> Walked;

    fn built<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        at: PointId,
    ) -> Walked;

    fn bound<'w>(
        &self,
        pattern: &'w TypedPattern,
        matched: MatchedValue<'_>,
        changes: &mut LayerChanges<'w>,
    ) -> Vec<(&'w TypedBinder, Holdings)>;

    fn called<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        call: CalledHoldings<'_, 'w>,
    ) -> Holdings;

    fn coerced<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        walked: Walked,
    ) -> Walked;

    fn arguments(&self) -> &dyn ArgumentRules;
}
