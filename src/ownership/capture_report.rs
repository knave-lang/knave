use std::collections::{BTreeMap, BTreeSet};

use rustc_hash::FxHashSet;

use super::copying::Copying;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{ClosureFacts, ClosureKind};

#[derive(Clone, Default)]
pub(super) struct CaptureReport {
    moved: BTreeMap<BindingId, Span>,
    surely_moved: BTreeSet<BindingId>,
    changed: BTreeMap<BindingId, Span>,
}

impl CaptureReport {
    pub(super) fn take(&mut self, binding: BindingId, span: Span, copying: Copying) {
        if copying != Copying::Copies {
            self.moved.entry(binding).or_insert(span);
        }
        if copying == Copying::Moves {
            self.surely_moved.insert(binding);
        }
    }

    pub(super) fn change(&mut self, binding: BindingId, span: Span) {
        self.changed.entry(binding).or_insert(span);
    }

    pub(super) fn merge(&mut self, other: Self) {
        for (binding, span) in other.moved {
            self.moved.entry(binding).or_insert(span);
        }
        self.surely_moved.extend(other.surely_moved);
        for (binding, span) in other.changed {
            self.change(binding, span);
        }
    }

    pub(super) fn outside(&self, own: &FxHashSet<BindingId>) -> Self {
        Self {
            moved: Self::spans_outside(&self.moved, own),
            surely_moved: self.surely_moved_outside(own),
            changed: Self::spans_outside(&self.changed, own),
        }
    }

    fn spans_outside(
        spans: &BTreeMap<BindingId, Span>,
        own: &FxHashSet<BindingId>,
    ) -> BTreeMap<BindingId, Span> {
        (spans.iter())
            .filter(|(binding, _)| !own.contains(binding))
            .map(|(binding, span)| (*binding, *span))
            .collect()
    }

    fn surely_moved_outside(&self, own: &FxHashSet<BindingId>) -> BTreeSet<BindingId> {
        (self.surely_moved.iter().copied())
            .filter(|binding| !own.contains(binding))
            .collect()
    }

    pub(super) fn kind(&self) -> ClosureKind {
        if self.moved.is_empty() {
            self.kind_without_moves()
        } else {
            ClosureKind::FnOnce
        }
    }

    fn kind_when_taken(&self) -> ClosureKind {
        if self.surely_moved.is_empty() {
            self.kind_without_moves()
        } else {
            ClosureKind::FnOnce
        }
    }

    fn kind_without_moves(&self) -> ClosureKind {
        if self.changed.is_empty() {
            ClosureKind::Fn
        } else {
            ClosureKind::FnMut
        }
    }

    pub(super) fn write_facts(self, facts: &mut ClosureFacts) {
        facts.kind_when_taken = self.kind_when_taken();
        facts.changed_capture =
            (self.changed.first_key_value()).map(|(binding, span)| (*binding, *span));
        facts.moved_captures = self.moved.into_iter().collect();
    }

    #[cfg(test)]
    pub(super) fn takes(&self, binding: BindingId) -> bool {
        self.moved.contains_key(&binding)
    }
}
