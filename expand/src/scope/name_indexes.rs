use std::ops::RangeInclusive;
use std::rc::Rc;

use super::name_lengths::NameLengths;
use super::qualified_names::QualifiedNames;
use crate::core::Namespace;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct NameIndexes {
    qualified_names: QualifiedNames,
    name_lengths: NameLengths,
}

impl NameIndexes {
    pub(super) fn record(&mut self, key: &(Rc<str>, Namespace)) {
        self.qualified_names.record(key);
        self.name_lengths.record(key);
    }

    pub(super) fn retain_lengths(&mut self, keeps: impl Fn(&(Rc<str>, Namespace)) -> bool) {
        self.name_lengths.retain(keeps);
    }

    pub(super) fn clear_lengths(&mut self) {
        self.name_lengths = NameLengths::default();
    }

    pub(super) fn ending_in(&self, last_segment: Rc<str>, namespace: Namespace) -> &[Rc<str>] {
        self.qualified_names.ending_in(last_segment, namespace)
    }

    pub(super) fn named_within(
        &self,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = &str> {
        self.name_lengths.named_within(namespace, lengths)
    }
}
