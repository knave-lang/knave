use std::ops::RangeInclusive;
use std::rc::Rc;

#[cfg(test)]
use super::imported_counts::ImportedCounts;
use super::imported_names::ImportedNames;
use super::name_entries::NameEntries;
use super::name_key::NameKey;
use super::saved_exports::SavedExports;
use super::saved_names::SavedNames;
use super::{Scope, ScopeSet};
use crate::core::{BindingId, ModuleId, Namespace};

#[derive(Default)]
pub(super) struct PreludeNames {
    saved: SavedNames,
    imported: ImportedNames,
}

impl PreludeNames {
    pub(super) fn adopt_saved(&mut self, saved: SavedNames) {
        self.saved = saved;
    }

    pub(super) fn import(&mut self, scope: Scope, base: ModuleId, exports: SavedExports) {
        self.imported.add(scope, base, exports);
    }

    pub(super) fn imported_with_scopes(
        &self,
        scopes: &ScopeSet,
        name: &str,
        namespace: Namespace,
    ) -> Option<BindingId> {
        self.imported
            .bound_with_scopes(scopes, NameKey::new(name, namespace))
    }

    pub(super) fn visit_entries_seen_from<'t>(
        &'t self,
        scopes: &ScopeSet,
        key: NameKey<'_>,
        visit: &mut impl FnMut(&'t NameEntries),
    ) {
        self.imported.visit_entries_seen_from(scopes, key, visit);
        self.saved.visit_entries_seen_from(scopes, key, visit);
    }

    pub(super) fn qualified_ending_in(
        &self,
        last_segment: Rc<str>,
        namespace: Namespace,
    ) -> &[Rc<str>] {
        self.imported.qualified_ending_in(last_segment, namespace)
    }

    pub(super) fn named_within(
        &self,
        scopes: &ScopeSet,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = &'static str> {
        let imported = (self.imported).named_within(scopes, namespace, lengths.clone());
        imported.chain(self.saved.named_within(scopes, namespace, lengths))
    }

    #[cfg(test)]
    pub(super) fn all(&self) -> impl Iterator<Item = (Rc<str>, Namespace, &NameEntries)> {
        self.imported.all().chain(self.saved.all())
    }

    pub(super) fn all_of(&self, namespace: Namespace) -> impl Iterator<Item = &NameEntries> {
        self.imported
            .all_of(namespace)
            .chain(self.saved.all_of(namespace))
    }

    #[cfg(test)]
    pub(super) fn is_saved_decoded(&self, name: &str, namespace: Namespace) -> bool {
        self.saved.is_decoded(name, namespace)
    }

    #[cfg(test)]
    pub(super) fn imported_counts(&self) -> ImportedCounts {
        self.imported.counts()
    }
}
