use std::collections::BTreeMap;

use rustc_hash::FxHashSet;

use super::refused_read::RefusedRead;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostics;
use crate::source::Span;
use crate::types::fields::{FieldVisibility, JudgedReads, ReadInMember};
use crate::types::function_uses::NamedUse;
use crate::types::typed::TypedProgram;

#[derive(Clone, Default)]
pub(in crate::types) struct PrivateReadVerdict {
    refused: Vec<RefusedRead>,
    relaying: FxHashSet<(Option<BindingId>, Span)>,
    judged: JudgedReads,
}

impl PrivateReadVerdict {
    pub(in crate::types) fn of_a_passed_run() -> Self {
        Self {
            judged: JudgedReads::Every,
            ..Self::default()
        }
    }

    pub(super) fn refuse(&mut self, read: RefusedRead) {
        if !self.refused.iter().any(|known| known.repeats(&read)) {
            self.refused.push(read);
        }
    }

    pub(super) fn relay(&mut self, uses: impl IntoIterator<Item = NamedUse>) {
        (self.relaying).extend(uses.into_iter().map(|used| (used.used, used.named_at)));
    }

    pub(super) fn is_relayed_by(&self, used: &NamedUse) -> bool {
        self.relaying.contains(&(used.used, used.named_at))
    }

    pub(super) fn judge(&mut self, read: Option<ReadInMember>) {
        self.judged.add(read);
    }

    pub(in crate::types) fn judged(&self) -> &JudgedReads {
        &self.judged
    }

    pub(in crate::types) fn refusals(&self, typed: &TypedProgram) -> Diagnostics {
        let visibility = FieldVisibility::new(&typed.declarations, &typed.bindings);
        let refusals = (self.labels_by_place().into_iter()).filter_map(|(place, labels)| {
            let (refused_at, owner) = place;
            visibility.refusal_at(refused_at, owner, &labels)
        });
        Diagnostics::from_iter(refusals)
    }

    fn labels_by_place(&self) -> BTreeMap<(Span, BindingId), Vec<&FieldLabel>> {
        let mut by_place: BTreeMap<(Span, BindingId), Vec<&FieldLabel>> = BTreeMap::new();
        for read in &self.refused {
            let labels = by_place.entry(read.place()).or_default();
            if !labels.iter().any(|known| known.name == read.label().name) {
                labels.push(read.label());
            }
        }
        by_place
    }
}
