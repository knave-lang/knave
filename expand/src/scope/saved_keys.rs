use std::ops::RangeInclusive;

use super::name_key::NameKey;
use super::saved_key::SavedKey;
use super::saved_lengths::{SavedLengths, SavedLengthsBuilder};
use super::saved_namespace::SavedNamespace;
use super::saved_texts::{SavedTexts, SavedTextsBuilder};
use crate::core::Namespace;

#[derive(Clone, Copy, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(bound(deserialize = "'de: 'static"))]
pub(super) struct SavedKeys {
    texts: SavedTexts,
    lengths: SavedLengths,
}

impl SavedKeys {
    pub(super) fn position(&self, key: NameKey<'_>) -> Option<usize> {
        self.texts.position(key)
    }

    pub(super) fn key(&self, position: usize) -> (&'static str, Namespace) {
        let namespace = SavedNamespace::read(self.texts.tag(position));
        (self.texts.text(position), namespace.namespace())
    }

    pub(super) fn count(&self) -> usize {
        self.texts.count()
    }

    pub(super) fn named_within(
        self,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = &'static str> {
        let tag = SavedNamespace::of(namespace).code();
        let positions = self.lengths.positions_within(tag, lengths);
        positions.map(move |position| self.texts.text(position))
    }
}

#[derive(serde::Serialize)]
pub(super) struct SavedKeysBuilder {
    texts: SavedTextsBuilder,
    lengths: SavedLengthsBuilder,
}

impl SavedKeysBuilder {
    pub(super) fn for_count(count: usize) -> Self {
        Self {
            texts: SavedTextsBuilder::for_count(count),
            lengths: SavedLengthsBuilder::default(),
        }
    }

    pub(super) fn add(&mut self, key: NameKey<'_>) {
        self.texts.add(key);
        self.lengths.add(key.tagged());
    }
}

#[cfg(test)]
mod tests {
    use super::{SavedKeys, SavedKeysBuilder};
    use crate::core::Namespace;
    use crate::scope::name_key::NameKey;

    struct KeysFixture;

    impl KeysFixture {
        fn saved(keys: &[(&str, Namespace)]) -> SavedKeys {
            let mut builder = SavedKeysBuilder::for_count(keys.len());
            for (name, namespace) in keys {
                builder.add(NameKey::new(name, *namespace));
            }
            let bytes = postcard::to_allocvec(&builder).expect("the keys save");
            postcard::from_bytes(bytes.leak()).expect("the keys load")
        }

        fn position(keys: &SavedKeys, name: &str, namespace: Namespace) -> Option<usize> {
            keys.position(NameKey::new(name, namespace))
        }
    }

    #[test]
    fn a_saved_key_is_found_in_its_namespace_only() {
        let keys = KeysFixture::saved(&[("map", Namespace::Value)]);
        assert_eq!(
            KeysFixture::position(&keys, "map", Namespace::Value),
            Some(0)
        );
        assert_eq!(KeysFixture::position(&keys, "map", Namespace::Type), None);
    }

    #[test]
    fn a_key_of_the_same_length_and_namespace_is_not_found() {
        let keys = KeysFixture::saved(&[("map", Namespace::Value)]);
        assert_eq!(KeysFixture::position(&keys, "mop", Namespace::Value), None);
    }

    #[test]
    fn one_name_in_two_namespaces_keeps_two_keys() {
        let keys = KeysFixture::saved(&[("str", Namespace::Value), ("str", Namespace::Type)]);
        assert_eq!(
            KeysFixture::position(&keys, "str", Namespace::Type),
            Some(1)
        );
        assert_eq!(keys.key(1), ("str", Namespace::Type));
    }

    #[test]
    fn a_missing_name_is_not_found() {
        let keys = KeysFixture::saved(&[("map", Namespace::Value)]);
        assert_eq!(
            KeysFixture::position(&keys, "filter", Namespace::Value),
            None
        );
    }

    #[test]
    fn every_name_of_a_full_table_is_found_at_its_position() {
        let names: Vec<String> = (0..200).map(|index| format!("name-{index}")).collect();
        let pairs: Vec<(&str, Namespace)> = names
            .iter()
            .map(|name| (name.as_str(), Namespace::Value))
            .collect();
        let keys = KeysFixture::saved(&pairs);
        let found = names
            .iter()
            .map(|name| KeysFixture::position(&keys, name, Namespace::Value));
        assert!(
            found
                .enumerate()
                .all(|(position, found)| found == Some(position))
        );
    }

    #[test]
    fn a_name_is_not_found_in_the_other_namespace_even_at_its_own_slot() {
        let names: Vec<String> = (0..64).map(|index| format!("name-{index}")).collect();
        let found_as_type = names.iter().filter(|name| {
            let keys = KeysFixture::saved(&[(name.as_str(), Namespace::Value)]);
            KeysFixture::position(&keys, name, Namespace::Type).is_some()
        });
        assert_eq!(found_as_type.count(), 0);
    }

    #[test]
    fn a_saved_key_table_is_four_slices_wide() {
        assert_eq!(size_of::<SavedKeys>(), 4 * size_of::<&[u8]>());
    }

    #[test]
    fn a_length_range_finds_the_names_of_its_namespace() {
        let keys = KeysFixture::saved(&[
            ("map", Namespace::Value),
            ("filter", Namespace::Value),
            ("vec", Namespace::Type),
        ]);
        let found: Vec<&str> = keys.named_within(Namespace::Value, 2..=4).collect();
        assert_eq!(found, ["map"]);
    }

    #[test]
    fn an_empty_table_finds_nothing() {
        let keys = KeysFixture::saved(&[]);
        assert_eq!(keys.count(), 0);
        assert_eq!(KeysFixture::position(&keys, "map", Namespace::Value), None);
    }
}
