use std::ops::RangeInclusive;
use std::rc::Rc;

use rustc_hash::FxHashMap;

use crate::core::Namespace;

#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(super) struct NameLengths {
    names: FxHashMap<(usize, Namespace), Vec<Rc<str>>>,
}

impl NameLengths {
    pub(super) fn record(&mut self, (name, namespace): &(Rc<str>, Namespace)) {
        let key = (name.chars().count(), *namespace);
        self.names.entry(key).or_default().push(Rc::clone(name));
    }

    pub(super) fn retain(&mut self, keeps: impl Fn(&(Rc<str>, Namespace)) -> bool) {
        for ((_, namespace), names) in &mut self.names {
            names.retain(|name| keeps(&(Rc::clone(name), *namespace)));
        }
        self.names.retain(|_, names| !names.is_empty());
    }

    pub(super) fn named_within(
        &self,
        namespace: Namespace,
        lengths: RangeInclusive<usize>,
    ) -> impl Iterator<Item = &str> {
        lengths
            .filter_map(move |length| self.names.get(&(length, namespace)))
            .flatten()
            .map(Rc::as_ref)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::NameLengths;
    use crate::core::Namespace;

    struct LengthsFixture {
        lengths: NameLengths,
    }

    impl LengthsFixture {
        fn of(names: &[(&str, Namespace)]) -> Self {
            let mut lengths = NameLengths::default();
            for (name, namespace) in names {
                lengths.record(&(Rc::from(*name), *namespace));
            }
            Self { lengths }
        }

        fn named_within(
            &self,
            namespace: Namespace,
            lengths: std::ops::RangeInclusive<usize>,
        ) -> Vec<&str> {
            let mut names: Vec<&str> = self.lengths.named_within(namespace, lengths).collect();
            names.sort_unstable();
            names
        }
    }

    #[test]
    fn a_length_range_finds_the_names_of_those_lengths_only() {
        let fixture = LengthsFixture::of(&[
            ("map", Namespace::Value),
            ("fold", Namespace::Value),
            ("filter", Namespace::Value),
        ]);
        assert_eq!(
            fixture.named_within(Namespace::Value, 3..=4),
            ["fold", "map"]
        );
    }

    #[test]
    fn a_length_counts_characters_not_bytes() {
        let fixture = LengthsFixture::of(&[("été", Namespace::Value)]);
        assert_eq!(fixture.named_within(Namespace::Value, 3..=3), ["été"]);
    }

    #[test]
    fn a_name_is_found_in_its_namespace_only() {
        let fixture = LengthsFixture::of(&[("map", Namespace::Type)]);
        assert!(fixture.named_within(Namespace::Value, 3..=3).is_empty());
    }

    #[test]
    fn a_name_that_is_not_kept_is_no_longer_found() {
        let mut fixture =
            LengthsFixture::of(&[("map", Namespace::Value), ("vec", Namespace::Value)]);
        fixture.lengths.retain(|(name, _)| name.as_ref() == "vec");
        assert_eq!(fixture.named_within(Namespace::Value, 3..=3), ["vec"]);
        fixture.lengths.retain(|_| false);
        assert!(fixture.lengths.names.is_empty());
    }
}
