use std::collections::BTreeMap;

use rustc_hash::FxHashSet;

use super::copying::Copying;
use super::given_kinds::GivenKinds;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::{ClosureKind, TypedLambda};

#[derive(Clone, Copy)]
struct CaptureMove {
    span: Span,
    copying: Copying,
}

#[derive(Clone, Default)]
pub(in crate::ownership) struct CaptureReport {
    moved: BTreeMap<BindingId, CaptureMove>,
    changed: BTreeMap<BindingId, Span>,
}

impl CaptureReport {
    pub(in crate::ownership) fn take(&mut self, binding: BindingId, span: Span, copying: Copying) {
        if copying != Copying::Copies {
            self.add_move(binding, CaptureMove { span, copying });
        }
    }

    fn add_move(&mut self, binding: BindingId, found: CaptureMove) {
        (self.moved.entry(binding))
            .and_modify(|known| known.copying = known.copying.max(found.copying))
            .or_insert(found);
    }

    pub(in crate::ownership) fn change(&mut self, binding: BindingId, span: Span) {
        self.changed.entry(binding).or_insert(span);
    }

    pub(in crate::ownership) fn merge(&mut self, other: Self) {
        for (binding, found) in other.moved {
            self.add_move(binding, found);
        }
        for (binding, span) in other.changed {
            self.change(binding, span);
        }
    }

    pub(in crate::ownership) fn outside(&self, own: &FxHashSet<BindingId>) -> Self {
        Self {
            moved: Self::entries_outside(&self.moved, own),
            changed: Self::entries_outside(&self.changed, own),
        }
    }

    fn entries_outside<Entry: Copy>(
        entries: &BTreeMap<BindingId, Entry>,
        own: &FxHashSet<BindingId>,
    ) -> BTreeMap<BindingId, Entry> {
        (entries.iter())
            .filter(|(binding, _)| !own.contains(binding))
            .map(|(binding, entry)| (*binding, *entry))
            .collect()
    }

    pub(super) fn kinds(&self) -> GivenKinds {
        GivenKinds::new(self.kind(), self.kind_when_taken())
    }

    fn kind(&self) -> ClosureKind {
        if self.moved.is_empty() {
            self.kind_without_moves()
        } else {
            ClosureKind::FnOnce
        }
    }

    fn kind_when_taken(&self) -> ClosureKind {
        if (self.moved.values()).any(|found| found.copying == Copying::Moves) {
            ClosureKind::FnOnce
        } else {
            self.kind_without_moves()
        }
    }

    fn kind_without_moves(&self) -> ClosureKind {
        if self.changed.is_empty() {
            ClosureKind::Fn
        } else {
            ClosureKind::FnMut
        }
    }

    pub(super) fn capture(&self) -> Option<BindingId> {
        match self.kind() {
            ClosureKind::Fn => None,
            ClosureKind::FnMut => self.changed.keys().next().copied(),
            ClosureKind::FnOnce => self.moved.keys().next().copied(),
        }
    }

    pub(in crate::ownership) fn write_to(&self, lambda: &mut TypedLambda) {
        lambda.kind = self.kind();
        lambda.facts.kind_when_taken = self.kind_when_taken();
        lambda.facts.changed_capture =
            (self.changed.first_key_value()).map(|(binding, span)| (*binding, *span));
        lambda.facts.moved_captures = (self.moved.iter())
            .map(|(binding, found)| (*binding, found.span))
            .collect();
    }
}
