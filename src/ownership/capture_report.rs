use std::collections::BTreeMap;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::source::Span;
use crate::types::{ClosureKind, TypedLambda};

#[derive(Clone, Default)]
pub struct CaptureReport {
    pub moved: BTreeMap<BindingId, Span>,
    pub changed: BTreeMap<BindingId, Span>,
}

impl CaptureReport {
    pub fn capture_of(
        kind: ClosureKind,
        changed: Option<(BindingId, Span)>,
        moved: Option<(BindingId, Span)>,
    ) -> Option<BindingId> {
        let captured = match kind {
            ClosureKind::Fn => None,
            ClosureKind::FnMut => changed,
            ClosureKind::FnOnce => moved,
        };
        captured.map(|(binding, _)| binding)
    }

    pub fn merge(&mut self, other: Self) {
        for (binding, span) in other.moved {
            self.moved.entry(binding).or_insert(span);
        }
        for (binding, span) in other.changed {
            self.changed.entry(binding).or_insert(span);
        }
    }

    pub fn outside(&self, own: &FxHashSet<BindingId>) -> Self {
        Self {
            moved: Self::captures_outside(&self.moved, own),
            changed: Self::captures_outside(&self.changed, own),
        }
    }

    pub fn patch(self, lambda: &mut TypedLambda) {
        lambda.kind = self.kind();
        lambda.facts.changed_capture = Self::first(&self.changed);
        lambda.facts.moved_captures = self.moved.into_iter().collect();
    }

    pub fn capture(&self) -> Option<BindingId> {
        Self::capture_of(
            self.kind(),
            Self::first(&self.changed),
            Self::first(&self.moved),
        )
    }

    pub fn kind(&self) -> ClosureKind {
        if !self.moved.is_empty() {
            ClosureKind::FnOnce
        } else if !self.changed.is_empty() {
            ClosureKind::FnMut
        } else {
            ClosureKind::Fn
        }
    }

    fn captures_outside(
        captures: &BTreeMap<BindingId, Span>,
        own: &FxHashSet<BindingId>,
    ) -> BTreeMap<BindingId, Span> {
        captures
            .iter()
            .filter(|(binding, _)| !own.contains(binding))
            .map(|(binding, span)| (*binding, *span))
            .collect()
    }

    fn first(captures: &BTreeMap<BindingId, Span>) -> Option<(BindingId, Span)> {
        captures
            .first_key_value()
            .map(|(binding, span)| (*binding, *span))
    }
}
