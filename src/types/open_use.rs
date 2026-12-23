use rustc_hash::FxHashSet;

use super::literal_kind::LiteralKind;
use super::ty::GenericId;

#[derive(Default)]
pub(super) struct OpenUse {
    receivers: Vec<GenericId>,
    number: Option<LiteralKind>,
}

impl OpenUse {
    pub(super) fn receive(&mut self, generic: GenericId) {
        self.receivers.push(generic);
    }

    pub(super) fn meet_number(&mut self, kind: LiteralKind) {
        self.number = LiteralKind::merge(self.number, Some(kind));
    }

    pub(super) fn number(&self) -> Option<LiteralKind> {
        self.number
    }

    pub(super) fn meets_any(&self, generics: &FxHashSet<GenericId>) -> bool {
        self.count_of(generics) > 0
    }

    pub(super) fn count_of(&self, generics: &FxHashSet<GenericId>) -> usize {
        (self.receivers.iter())
            .filter(|receiver| generics.contains(receiver))
            .count()
    }
}
