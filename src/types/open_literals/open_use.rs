use rustc_hash::FxHashSet;

use super::literal_kind::LiteralKind;
use super::written_number::WrittenNumber;
use crate::source::Span;
use crate::types::ty::GenericId;

#[derive(Default)]
pub(in crate::types) struct OpenUse {
    receivers: Vec<GenericId>,
    number: Option<LiteralKind>,
    floats: Vec<Span>,
}

impl OpenUse {
    pub(in crate::types) fn receive(&mut self, generic: GenericId) {
        self.receivers.push(generic);
    }

    pub(in crate::types) fn meet_number(&mut self, number: WrittenNumber) {
        self.number = LiteralKind::merge(self.number, Some(number.kind));
        self.floats.extend(number.float_span());
    }

    pub(in crate::types) fn number(&self) -> Option<LiteralKind> {
        self.number
    }

    pub(in crate::types) fn floats(&self) -> &[Span] {
        &self.floats
    }

    pub(in crate::types) fn meets_any(&self, generics: &FxHashSet<GenericId>) -> bool {
        self.count_of(generics) > 0
    }

    pub(in crate::types) fn count_of(&self, generics: &FxHashSet<GenericId>) -> usize {
        (self.receivers.iter())
            .filter(|receiver| generics.contains(receiver))
            .count()
    }
}
