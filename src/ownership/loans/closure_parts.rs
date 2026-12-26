use std::mem;

use super::capture_uses::{CaptureUse, CaptureUses};
use super::move_rules::MoveRules;
use super::reached_part::{ReachedPart, ReachedParts};
use crate::core::BindingId;
use crate::ownership::definitions::LocalDefinitions;
use crate::types::{ClosureFacts, TypedLambda};

#[derive(Default)]
pub struct ClosureParts<'l> {
    pub lent: Vec<ReachedPart<'l>>,
    pub taken: Vec<ReachedPart<'l>>,
    beside_a_move: Vec<ReachedPart<'l>>,
}

impl<'l> ClosureParts<'l> {
    pub fn of(closure: &'l TypedLambda, rules: &MoveRules<'_>) -> Self {
        let facts = &closure.facts;
        let own = LocalDefinitions::default().of(closure);
        let mut parts = Self::default();
        let captured = CaptureUses::in_body_of(closure).into_iter();
        for used in captured.filter(|used| !own.contains(&used.place.root())) {
            parts.reach(facts, &ReachedParts::new(rules, &used), &used);
        }
        parts.take_what_overlaps_a_move();
        parts.taken = Self::without_covered(parts.taken);
        parts
    }

    fn take_what_overlaps_a_move(&mut self) {
        let (taken, lent): (Vec<_>, Vec<_>) = mem::take(&mut self.beside_a_move)
            .into_iter()
            .partition(|part| (self.taken.iter()).any(|moved| moved.place.overlaps(&part.place)));
        self.taken.extend(taken);
        self.lent.extend(lent);
    }

    fn reach(
        &mut self,
        facts: &ClosureFacts,
        reached: &ReachedParts<'_, 'l>,
        used: &CaptureUse<'l>,
    ) {
        if Self::is_lent(facts, used.place.root()) {
            self.lent.extend(reached.borrowed());
        } else if facts.is_move() {
            self.taken.extend(reached.taken_when_made());
        } else if Self::is_moved_by(facts, used) {
            self.taken.extend(reached.taken_by_a_call());
        } else {
            self.beside_a_move.extend(reached.borrowed());
        }
    }

    pub fn taken_by(closure: &'l TypedLambda, rules: &MoveRules<'_>) -> Vec<ReachedPart<'l>> {
        let facts = &closure.facts;
        if facts.is_move() || !facts.moved_captures.is_empty() {
            Self::of(closure, rules).taken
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
        part.place.root() == other.place.root() && part.place.path().covers(other.place.path())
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
