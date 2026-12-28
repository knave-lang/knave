use std::mem;
use std::rc::Rc;

use super::capture_holding::CaptureHolding;
use super::capture_use::CaptureUse;
use super::capture_uses::CaptureUses;
use super::loan_rules::LoanRules;
use super::reached_part::{ReachedPart, ReachedParts};
use super::unevaluated_operands::UnevaluatedOperands;
use super::value_target::ValueTarget;
use crate::core::{BindingId, OperandUse};
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{ClosureFacts, TypedLambda};

#[derive(Clone, Copy)]
struct Capturing<'f> {
    facts: &'f ClosureFacts,
    taking: OperandUse,
}

#[derive(Default)]
pub struct ClosureParts<'l> {
    pub lent: Vec<ReachedPart<'l>>,
    pub taken: Vec<ReachedPart<'l>>,
    pub possibly_taken: Vec<ReachedPart<'l>>,
    beside_a_move: Vec<ReachedPart<'l>>,
}

impl<'l> ClosureParts<'l> {
    pub fn of(closure: &'l TypedLambda, rules: &LoanRules<'_>) -> Self {
        let facts = &closure.facts;
        let own = LocalDefinitions::default().of(closure);
        let mut parts = Self::default();
        let unevaluated = UnevaluatedOperands::new(Rc::clone(&own), rules.value_uses().operands());
        let captured = CaptureUses::outside(unevaluated, closure).into_iter();
        for used in captured.filter(|used| !own.contains(&used.place.root())) {
            let reached = ReachedParts::new(rules.type_moves(), &used);
            match rules.value_uses().by(used.target) {
                OperandUse::Unevaluated | OperandUse::Untouched => {}
                taking => parts.reach(Capturing { facts, taking }, &reached, &used),
            }
        }
        parts.take_what_overlaps_a_move();
        parts.taken = Self::without_covered(parts.taken);
        parts
    }

    fn take_what_overlaps_a_move(&mut self) {
        let (taken, lent): (Vec<_>, Vec<_>) = mem::take(&mut self.beside_a_move)
            .into_iter()
            .partition(|part| {
                (self.taken.iter().chain(&self.possibly_taken))
                    .any(|moved| moved.place().overlaps(part.place()))
            });
        self.taken.extend(taken);
        self.lent.extend(lent);
    }

    fn reach(
        &mut self,
        capturing: Capturing<'_>,
        reached: &ReachedParts<'_, 'l>,
        used: &CaptureUse<'l>,
    ) {
        let Capturing { facts, taking } = capturing;
        if Self::is_lent(facts, used.place.root()) {
            let holding = Self::holding(capturing, used);
            let lent = reached.borrowed().into_iter();
            self.lent.extend(lent.map(|part| part.held_as(holding)));
        } else if facts.is_move() {
            self.taken.extend(reached.taken_when_made());
        } else if taking == OperandUse::Borrowed || !Self::is_moved_by(facts, used) {
            self.beside_a_move.extend(reached.borrowed());
        } else if taking == OperandUse::PossiblyTaken {
            self.possibly_taken.extend(reached.taken_by_a_call());
        } else {
            self.taken.extend(reached.taken_by_a_call());
        }
    }

    fn holding(capturing: Capturing<'_>, used: &CaptureUse<'l>) -> CaptureHolding {
        if capturing.facts.is_move() {
            CaptureHolding::Owned
        } else if capturing.taking == OperandUse::Borrowed
            || matches!(used.target, ValueTarget::Callee)
        {
            CaptureHolding::Borrowed
        } else {
            CaptureHolding::OwnedUnlessCopied
        }
    }

    pub fn taken_by(closure: &'l TypedLambda, rules: &LoanRules<'_>) -> Vec<ReachedPart<'l>> {
        let facts = &closure.facts;
        if facts.is_move() || !facts.moved_captures.is_empty() {
            let parts = Self::of(closure, rules);
            (parts.taken.into_iter().chain(parts.possibly_taken)).collect()
        } else {
            Vec::new()
        }
    }

    fn is_lent(facts: &ClosureFacts, root: BindingId) -> bool {
        if facts.is_move() {
            facts.copied_captures().contains(&root)
        } else {
            (facts.moved_captures.iter()).all(|(moved, _)| *moved != root)
        }
    }

    fn is_moved_by(facts: &ClosureFacts, used: &CaptureUse<'_>) -> bool {
        (facts.moved_captures).contains(&(used.place.root(), used.read.span))
    }

    fn covers(part: &ReachedPart<'l>, other: &ReachedPart<'l>) -> bool {
        part.place().root() == other.place().root()
            && part.place().path().covers(other.place().path())
    }

    fn without_covered(taken: Vec<ReachedPart<'l>>) -> Vec<ReachedPart<'l>> {
        let mut kept: Vec<ReachedPart<'l>> = Vec::new();
        for part in taken {
            if kept.iter().any(|known| Self::covers(known, &part)) {
                continue;
            }
            kept.retain(|known| !Self::covers(&part, known));
            kept.push(part);
        }
        kept
    }
}
