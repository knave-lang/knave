use std::cell::OnceCell;
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use super::name_entries::NameEntries;
use super::name_key::NameKey;
use super::saved_group_table::SavedGroupTable;
use super::saved_keys::{SavedKeys, SavedKeysBuilder};
use super::saved_name_groups::SavedNameGroups;
use super::saved_namespace::SavedNamespace;
use super::saved_words::{SavedWords, SavedWordsBuilder};
use super::{Scope, ScopeSet, Scopes};
use crate::core::Namespace;

#[derive(serde::Serialize)]
pub struct NameTables {
    prelude_scopes: Range<Scope>,
    keys: SavedKeysBuilder,
    group_ranges: SavedWordsBuilder<{ SavedNames::RANGE_WIDTH }>,
    groups: SavedWordsBuilder<{ SavedGroupTable::ROW_WIDTH }>,
    entries: Vec<u8>,
}

impl NameTables {
    pub(super) fn of(
        entries: Vec<(Rc<str>, Namespace, NameEntries)>,
        prelude_scopes: Range<Scope>,
    ) -> Self {
        assert!(
            entries
                .iter()
                .all(|(_, _, held)| held.is_within(&prelude_scopes)),
            "every saved name is bound under a prelude scope"
        );
        let mut tables = Self {
            prelude_scopes,
            keys: SavedKeysBuilder::for_count(entries.len()),
            group_ranges: SavedWordsBuilder::default(),
            groups: SavedWordsBuilder::default(),
            entries: Vec::new(),
        };
        let mut sorted = entries;
        sorted.sort_by(|left, right| {
            (&left.0, SavedNamespace::of(left.1)).cmp(&(&right.0, SavedNamespace::of(right.1)))
        });
        for (name, namespace, entries) in &sorted {
            tables.add(NameKey::new(name, *namespace), entries);
        }
        tables
    }

    fn add(&mut self, key: NameKey<'_>, entries: &NameEntries) {
        self.keys.add(key);
        let groups_start = self.groups.rows();
        for (anchor, group) in entries.anchored_groups() {
            let entries_start = self.entries.len();
            self.entries
                .extend(postcard::to_allocvec(&group).expect("every name entry serializes"));
            let row = [anchor.word() as usize, entries_start, self.entries.len()];
            self.groups.push(row);
        }
        self.group_ranges.push([groups_start, self.groups.rows()]);
    }
}

type SavedParts = (
    Range<Scope>,
    SavedKeys,
    &'static [u8],
    &'static [u8],
    &'static [u8],
);

pub struct SavedNames {
    prelude_scopes: Range<Scope>,
    keys: SavedKeys,
    group_ranges: SavedWords<{ Self::RANGE_WIDTH }>,
    groups: SavedGroupTable,
    decoded: Vec<OnceCell<Box<SavedNameGroups>>>,
}

impl<'de: 'static> serde::Deserialize<'de> for SavedNames {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let (prelude_scopes, keys, group_ranges, groups, entries): SavedParts =
            serde::Deserialize::deserialize(deserializer)?;
        Ok(Self {
            prelude_scopes,
            keys,
            group_ranges: SavedWords::new(group_ranges),
            groups: SavedGroupTable::new(groups, entries),
            decoded: (0..keys.count()).map(|_| OnceCell::new()).collect(),
        })
    }
}

impl Default for SavedNames {
    fn default() -> Self {
        let nothing = Scopes::default().next_scope();
        Self {
            prelude_scopes: nothing..nothing,
            keys: SavedKeys::default(),
            group_ranges: SavedWords::new(&[]),
            groups: SavedGroupTable::new(&[], &[]),
            decoded: Vec::new(),
        }
    }
}

impl SavedNames {
    const RANGE_WIDTH: usize = 2;

    pub(super) fn visit_entries_seen_from<'t>(
        &'t self,
        scopes: &ScopeSet,
        key: NameKey<'_>,
        visit: &mut impl FnMut(&'t NameEntries),
    ) {
        if !scopes.may_hold_scope_in(&self.prelude_scopes) {
            return;
        }
        if let Some(position) = self.keys.position(key) {
            self.decoded(position).visit_seen_from(scopes, visit);
        }
    }

    #[cfg(test)]
    pub(super) fn all(&self) -> impl Iterator<Item = (Rc<str>, Namespace, &NameEntries)> {
        (0..self.decoded.len()).flat_map(|position| {
            let (name, namespace) = self.keys.key(position);
            let name: Rc<str> = Rc::from(name);
            (self.decoded(position).all()).map(move |group| (Rc::clone(&name), namespace, group))
        })
    }

    pub(super) fn named_within(
        &self,
        scopes: &ScopeSet,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = &'static str> {
        let seen = scopes.may_hold_scope_in(&self.prelude_scopes);
        let names = seen.then(|| self.keys.named_within(namespace, lengths));
        names.into_iter().flatten()
    }

    pub(super) fn all_of(&self, namespace: Namespace) -> impl Iterator<Item = &NameEntries> {
        (0..self.decoded.len())
            .filter(move |position| self.keys.key(*position).1 == namespace)
            .flat_map(|position| self.decoded(position).all())
    }

    #[cfg(test)]
    pub(super) fn is_decoded(&self, name: &str, namespace: Namespace) -> bool {
        self.decoded_groups(name, namespace) > 0
    }

    #[cfg(test)]
    pub(super) fn decoded_groups(&self, name: &str, namespace: Namespace) -> usize {
        let position = self.keys.position(NameKey::new(name, namespace));
        let groups = position.and_then(|position| self.decoded[position].get());
        groups.map_or(0, |groups| groups.decoded_count())
    }

    fn decoded(&self, position: usize) -> &SavedNameGroups {
        self.decoded[position].get_or_init(|| {
            let [start, end] = self.group_ranges.row(position);
            Box::new(SavedNameGroups::new(
                self.groups,
                start as usize..end as usize,
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::rc::Rc;

    use super::{NameTables, SavedNames};
    use crate::core::{BindingId, Namespace};
    use crate::scope::name_entries::NameEntries;
    use crate::scope::name_key::NameKey;
    use crate::scope::{Phase, Scope, ScopeKind, ScopeSet, Scopes};

    struct SavedNamesFixture {
        first: Scope,
        second: Scope,
        outside: Scope,
        prelude_scopes: Range<Scope>,
    }

    impl SavedNamesFixture {
        fn new() -> Self {
            let mut scopes = Scopes::default();
            let start = scopes.next_scope();
            let (first, second) = (
                scopes.fresh(ScopeKind::Local),
                scopes.fresh(ScopeKind::Local),
            );
            let prelude_scopes = start..scopes.next_scope();
            Self {
                first,
                second,
                outside: scopes.fresh(ScopeKind::Local),
                prelude_scopes,
            }
        }

        fn saved(&self, keys: &[(&str, Namespace)]) -> SavedNames {
            let entries = keys
                .iter()
                .enumerate()
                .map(|(index, (name, namespace))| {
                    let bound = self.bound(&[(vec![self.first], index)]);
                    (Rc::from(*name), *namespace, bound)
                })
                .collect();
            Self::save(NameTables::of(entries, self.prelude_scopes.clone()))
        }

        fn saved_under_every_anchor(&self, name: &str) -> SavedNames {
            let bound = self.bound(&[
                (vec![self.first], 0),
                (vec![self.first, self.second], 1),
                (vec![self.second], 2),
            ]);
            let entries = vec![(Rc::from(name), Namespace::Value, bound)];
            Self::save(NameTables::of(entries, self.prelude_scopes.clone()))
        }

        fn bound(&self, scope_sets: &[(Vec<Scope>, usize)]) -> NameEntries {
            let mut entries = NameEntries::default();
            for (scopes, index) in scope_sets {
                let binding = BindingId::from_index(*index as u32);
                (entries.bind(&ScopeSet::of(scopes), binding, Phase::Runtime))
                    .expect("each scope set is bound once");
            }
            entries
        }

        fn save(tables: NameTables) -> SavedNames {
            let bytes = postcard::to_allocvec(&tables).expect("the tables serialize");
            postcard::from_bytes(bytes.leak()).expect("the tables load")
        }

        fn seen(saved: &SavedNames, name: &str, scopes: &[Scope]) -> Vec<BindingId> {
            let mut seen = Vec::new();
            let scopes = ScopeSet::of(scopes);
            let key = NameKey::new(name, Namespace::Value);
            saved.visit_entries_seen_from(&scopes, key, &mut |entries| {
                let visible = entries.visible(&scopes, Phase::Runtime);
                seen.extend(visible.iter().map(|entry| entry.binding()));
            });
            seen
        }
    }

    #[test]
    fn one_name_in_two_namespaces_keeps_two_rows() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("str", Namespace::Value), ("str", Namespace::Type)]);
        assert_eq!(saved.all_of(Namespace::Value).count(), 1);
        assert_eq!(saved.all_of(Namespace::Type).count(), 1);
        assert_eq!(saved.all().count(), 2);
    }

    #[test]
    fn the_names_within_a_length_range_are_listed_under_a_prelude_scope() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("map", Namespace::Value), ("filter", Namespace::Value)]);
        let scopes = ScopeSet::of(&[fixture.first]);
        let named: Vec<&str> = saved
            .named_within(&scopes, Namespace::Value, 3..=3)
            .collect();
        assert_eq!(named, ["map"]);
    }

    #[test]
    fn scopes_outside_the_prelude_list_no_saved_name() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("map", Namespace::Value)]);
        let scopes = ScopeSet::of(&[fixture.outside]);
        assert_eq!(
            saved.named_within(&scopes, Namespace::Value, 0..=9).count(),
            0
        );
    }

    #[test]
    fn an_empty_table_finds_nothing() {
        let fixture = SavedNamesFixture::new();
        let seen = SavedNamesFixture::seen(&SavedNames::default(), "map", &[fixture.first]);
        assert!(seen.is_empty());
    }

    #[test]
    fn a_lookup_decodes_only_its_name() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("map", Namespace::Value), ("filter", Namespace::Value)]);
        SavedNamesFixture::seen(&saved, "map", &[fixture.first]);
        assert!(saved.is_decoded("map", Namespace::Value));
        assert!(!saved.is_decoded("filter", Namespace::Value));
    }

    #[test]
    fn a_listing_by_namespace_skips_the_other_namespace() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("map", Namespace::Value), ("vec", Namespace::Type)]);
        assert_eq!(saved.all_of(Namespace::Type).count(), 1);
        assert!(!saved.is_decoded("map", Namespace::Value));
    }

    #[test]
    fn a_lookup_decodes_only_the_groups_its_scopes_anchor() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved_under_every_anchor("map");
        let seen = SavedNamesFixture::seen(&saved, "map", &[fixture.first]);
        assert_eq!(seen, [BindingId::from_index(0)]);
        assert_eq!(saved.decoded_groups("map", Namespace::Value), 1);
    }

    #[test]
    fn a_lookup_sees_each_anchor_of_its_scopes() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved_under_every_anchor("map");
        let seen = SavedNamesFixture::seen(&saved, "map", &[fixture.first, fixture.second]);
        assert_eq!(seen, [0, 1, 2].map(BindingId::from_index));
    }

    #[test]
    fn a_lookup_past_the_last_anchor_decodes_nothing() {
        let fixture = SavedNamesFixture::new();
        let saved = fixture.saved(&[("map", Namespace::Value)]);
        let seen = SavedNamesFixture::seen(&saved, "map", &[fixture.second]);
        assert!(seen.is_empty());
        assert_eq!(saved.decoded_groups("map", Namespace::Value), 0);
    }
}
