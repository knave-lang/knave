use super::argument_rules::ArgumentRules;
use super::borrowed_copies::BorrowedCopies;
use super::borrowed_value::BorrowedValue;
use super::call_result::CallResult;
use super::callback_items::CallbackItems;
use super::called_holdings::CalledHoldings;
use super::changed_holdings::ChangedHoldings;
use super::collapsed_onto::CollapsedOntoOneReference;
use super::copied_out_of::CopiedOutOf;
use super::expression_walk::ExpressionWalk;
use super::field_reads::FieldReads;
use super::field_walk::FieldWalk;
use super::holding_rules::HoldingRules;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::matched_value::MatchedValue;
use super::part_walk::PartWalk;
use super::pattern_binders::PatternBinders;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBinder, TypedExpr, TypedExprKind, TypedPattern, TypedStructExpr};

pub struct PossibleHoldings;

impl HoldingRules for PossibleHoldings {
    fn borrowed<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        borrowed: BorrowedValue<'w>,
        at: PointId,
    ) -> Walked {
        let root = walk.place_root(borrowed.value, at);
        let held = self.lent(borrowed.value, root.held, walk.builder().changes());
        let owner = FieldReads::new(walk.builder().changes()).owner(borrowed.value);
        let read = Walked::holding(root.end, held);
        let lent = match borrowed.lending() {
            Some(lending) => walk.lend_after(read, lending),
            None => {
                let lender = walk.builder().lender(read.end);
                read.beside_a_loan_of(borrowed.value, lender)
            }
        };
        lent.borrowed_from(owner)
    }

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
    ) -> Walked {
        FieldWalk::new(walk).read(read, at)
    }

    fn built<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => {
                PartWalk::new(walk).fields(*owner, fields, at)
            }
            TypedExprKind::Struct(TypedStructExpr::Update(owner, base, fields)) => {
                let read = walk.expr(base, at);
                let left = PartWalk::new(walk).left_by_update(&base.ty, fields, read.held);
                let stored = PartWalk::new(walk).fields(*owner, fields, read.end);
                Walked::holding(stored.end, left.merged(stored.held))
            }
            TypedExprKind::Variant(variant, payload, _) => {
                PartWalk::new(walk).payload(*variant, payload, at)
            }
            _ => walk.sequence(value.children(), at),
        }
    }

    fn bound<'w>(
        &self,
        pattern: &'w TypedPattern,
        matched: MatchedValue<'_>,
        changes: &mut LayerChanges<'w>,
    ) -> Vec<(&'w TypedBinder, Holdings)> {
        PatternBinders::new(changes).holding(pattern, matched)
    }

    fn called<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        call: CalledHoldings<'_, 'w>,
    ) -> Holdings {
        let result = CallResult::new(call.site, walk.rules());
        let reads = result.item_reads(walk);
        let captured = reads.captured().held_at(call.at, walk.builder());
        let items = CallbackItems::new(reads, captured);
        let held = result.holdings(call.passed, &items, walk.builder().changes());
        call.site.kept_by_the_result(held, call.callee)
    }

    fn coerced<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        walked: Walked,
    ) -> Walked {
        let copied = walk.rules().coercions().references_copied_away_by(value);
        if copied == Some(0) {
            return walked;
        }
        let references = copied.unwrap_or_default();
        let held = self.copied_out_of(references, walked.held, walk.builder().changes());
        Walked::holding(walked.end, held)
    }

    fn arguments(&self) -> &dyn ArgumentRules {
        self
    }
}

impl ArgumentRules for PossibleHoldings {
    fn lent(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings {
        FieldReads::new(changes).borrowed(value, held)
    }

    fn moved(&self, value: &TypedExpr, held: Holdings, changes: &mut LayerChanges<'_>) -> Holdings {
        FieldReads::new(changes).copied(value, held)
    }

    fn collapsed(
        &self,
        references: usize,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        ChangedHoldings::new(held, changes).by(CollapsedOntoOneReference { references })
    }

    fn copied_out_of(
        &self,
        references: usize,
        held: Holdings,
        changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        ChangedHoldings::new(held, changes).by(CopiedOutOf { references })
    }
}
