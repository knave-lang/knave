use super::argument_rules::ArgumentRules;
use super::borrowed_copies::BorrowedCopies;
use super::borrowed_value::BorrowedValue;
use super::called_holdings::CalledHoldings;
use super::crossed_layers::CrossedLayers;
use super::expression_walk::ExpressionWalk;
use super::held_value::HeldRole;
use super::holding_rules::HoldingRules;
use super::holdings::{Holdings, OutermostLayer};
use super::layer_changes::LayerChanges;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::matched_value::MatchedValue;
use super::passed_holdings::PassedHoldings;
use super::place_reading::PlaceReading;
use super::point_id::PointId;
use super::stored_references::StoredReferences;
use super::struct_update::StructUpdate;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_borrows::{CopiedReferences, KeptBorrows};
use crate::ownership::one_lifetime_structs::OneLifetimeStructs;
use crate::types::{PassedCall, PositionTie, TypedBinder, TypedExpr, TypedPattern, TypedProgram};

pub struct CertainHoldings<'p> {
    program: &'p TypedProgram,
    ties: &'p dyn CallTies,
    kept: &'p dyn KeptBorrows,
    one_lifetime: OneLifetimeStructs<'p>,
}

impl<'p> CertainHoldings<'p> {
    pub fn new(
        program: &'p TypedProgram,
        ties: &'p dyn CallTies,
        kept: &'p dyn KeptBorrows,
    ) -> Self {
        Self {
            program,
            ties,
            kept,
            one_lifetime: OneLifetimeStructs::new(program),
        }
    }

    fn stored_references(&self) -> StoredReferences<'_> {
        StoredReferences::new(self.program, self.kept, &self.one_lifetime)
    }

    fn updated<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        update: &StructUpdate<'w>,
        at: PointId,
    ) -> Walked {
        let read = walk.expr(update.base(), at);
        let written = walk.sequence(update.written().collect(), read.end);
        if update.keeps_borrows_of_its_base(walk.rules(), self.kept) {
            Walked::holding(written.end, read.held.merged(written.held))
        } else {
            written
        }
    }

    fn passed_on(tie: PositionTie, passed: PassedHoldings) -> Holdings {
        match tie {
            PositionTie::Lent | PositionTie::Held | PositionTie::HeldThroughCallbacks => {
                Holdings::from(passed)
            }
            PositionTie::LentOutermost => Holdings::from(OutermostLayer(&Holdings::from(passed))),
            PositionTie::HeldBeneath => passed.beneath(),
        }
    }
}

impl HoldingRules for CertainHoldings<'_> {
    fn borrowed<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        borrowed: BorrowedValue<'w>,
        at: PointId,
    ) -> Walked {
        let read = walk.place_root(borrowed.value, at);
        let held = self
            .stored_references()
            .held_by_a_borrow_of(borrowed.value, read.held);
        let read = Walked::holding(read.end, held);
        match borrowed.lending() {
            Some(lending) => walk.lend_after(read, lending),
            None => read,
        }
    }

    fn dereferenced(
        &self,
        reference: &TypedExpr,
        copies: &BorrowedCopies<'_>,
        held: Holdings,
    ) -> Holdings {
        match self.kept.copied_references() {
            CopiedReferences::KeepTheirLoans => held.referent(),
            CopiedReferences::LoseTheirLoans => copies.dereferenced(reference, held),
        }
    }

    fn field_read<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        read: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let root = walk.expr(LoanPlace::owner_at_the_root(read), at);
        let stored = self.stored_references();
        let held = stored.held_by(read, root.held);
        let walked = Walked::holding(root.end, held);
        let place = LoanPlace::of(read).filter(|_| read.ty.is_reference());
        let span = read.span;
        match place {
            Some(place) if stored.are_read_through(read) => {
                walk.read_after(walked, PlaceReading { place, span })
            }
            Some(place) => {
                let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
                let within = Walked::holding(walked.end, walked.held.within());
                walk.lend_after(within, Lending::new(place, shared, span))
            }
            None => walked,
        }
    }

    fn built<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        match StructUpdate::of(value) {
            Some(update) => self.updated(walk, &update, at),
            None => walk.sequence(value.children(), at),
        }
    }

    fn bound<'w>(
        &self,
        pattern: &'w TypedPattern,
        matched: MatchedValue<'_>,
        _changes: &mut LayerChanges<'w>,
    ) -> Vec<(&'w TypedBinder, Holdings)> {
        let stored = self.stored_references();
        pattern
            .binders()
            .into_iter()
            .map(|binder| {
                let held = stored.held_by_part(&binder.ty, matched.ty, matched.held);
                (binder, held.into_owned())
            })
            .collect()
    }

    fn called<'w>(
        &self,
        _walk: &mut dyn ExpressionWalk<'w>,
        call: CalledHoldings<'_, 'w>,
    ) -> Holdings {
        let callee = call.site.callee();
        let arguments = call.site.arguments();
        let ties = self.ties.of(PassedCall { callee, arguments });
        let traced = self
            .ties
            .closures_traced_through(callee)
            .into_iter()
            .map(|closure| Holdings::from(HeldRole::CallResult.of(closure)));
        let passed = call
            .passed
            .into_iter()
            .enumerate()
            .filter_map(|(position, passed)| {
                let tie = ties.as_ref()?.tie_at(position)?;
                Some(Self::passed_on(tie, passed))
            });
        let held = traced
            .chain(passed)
            .fold(Holdings::default(), Holdings::merged);
        call.site.kept_by_the_result(held, call.callee)
    }

    fn coerced<'w>(
        &self,
        walk: &mut dyn ExpressionWalk<'w>,
        value: &'w TypedExpr,
        walked: Walked,
    ) -> Walked {
        if self.kept.references_share_a_lifetime_in(value) {
            return walked;
        }
        walked.beneath(walk.rules().coercions().references_copied_away_by(value))
    }

    fn arguments(&self) -> &dyn ArgumentRules {
        self
    }
}

impl ArgumentRules for CertainHoldings<'_> {
    fn copied_references(&self) -> CopiedReferences {
        self.kept.copied_references()
    }

    fn lent(&self, value: &TypedExpr, held: Holdings, _changes: &mut LayerChanges<'_>) -> Holdings {
        self.stored_references().held_by_a_borrow_of(value, held)
    }

    fn moved(
        &self,
        value: &TypedExpr,
        held: Holdings,
        _changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        self.stored_references().copied_from(value, held)
    }

    fn collapsed(
        &self,
        references: usize,
        held: Holdings,
        _changes: &mut LayerChanges<'_>,
    ) -> Holdings {
        CrossedLayers::from(references).dropped_from(held)
    }
}
