use std::convert::Infallible;

use crate::core::{BindingId, FieldLabel};

#[derive(Clone, Debug)]
pub struct AccessPath<K> {
    steps: Vec<AccessStep<K>>,
}

#[derive(Clone, Debug)]
pub enum AccessStep<K> {
    Field(BindingId, FieldLabel),
    Index(K),
    MapKey(K),
}

impl<K> AccessPath<K> {
    pub fn new(steps: Vec<AccessStep<K>>) -> Self {
        Self { steps }
    }

    pub fn steps(&self) -> &[AccessStep<K>] {
        &self.steps
    }

    pub fn is_the_whole_place(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.steps.iter().filter_map(AccessStep::key)
    }

    pub fn keys_mut(&mut self) -> impl Iterator<Item = &mut K> {
        self.steps.iter_mut().filter_map(AccessStep::key_mut)
    }

    pub fn map_keys<'p, L>(&'p self, mut convert: impl FnMut(&'p K) -> L) -> AccessPath<L> {
        let Ok(path) = self.try_map_keys(|key| Ok::<_, Infallible>(convert(key)));
        path
    }

    pub fn try_map_keys<'p, L, E>(
        &'p self,
        mut convert: impl FnMut(&'p K) -> Result<L, E>,
    ) -> Result<AccessPath<L>, E> {
        let steps = self.steps.iter().map(|step| {
            Ok(match step {
                AccessStep::Field(owner, label) => AccessStep::Field(*owner, label.clone()),
                AccessStep::Index(index) => AccessStep::Index(convert(index)?),
                AccessStep::MapKey(key) => AccessStep::MapKey(convert(key)?),
            })
        });
        Ok(AccessPath::new(steps.collect::<Result<_, E>>()?))
    }
}

impl<K> Default for AccessPath<K> {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl<K> AccessStep<K> {
    pub fn type_part(&self) -> Option<usize> {
        match self {
            Self::Field(..) => None,
            Self::Index(_) => Some(0),
            Self::MapKey(_) => Some(1),
        }
    }

    pub fn field(&self) -> Option<(BindingId, &FieldLabel)> {
        match self {
            Self::Field(owner, label) => Some((*owner, label)),
            Self::Index(_) | Self::MapKey(_) => None,
        }
    }

    pub fn index(&self) -> Option<&K> {
        match self {
            Self::Index(index) => Some(index),
            Self::Field(..) | Self::MapKey(_) => None,
        }
    }

    pub fn map_key(&self) -> Option<&K> {
        match self {
            Self::MapKey(key) => Some(key),
            Self::Field(..) | Self::Index(_) => None,
        }
    }

    pub fn field_owner(&self) -> Option<BindingId> {
        self.field().map(|(owner, _)| owner)
    }

    fn key(&self) -> Option<&K> {
        match self {
            Self::Field(..) => None,
            Self::Index(key) | Self::MapKey(key) => Some(key),
        }
    }

    fn key_mut(&mut self) -> Option<&mut K> {
        match self {
            Self::Field(..) => None,
            Self::Index(key) | Self::MapKey(key) => Some(key),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{AccessPath, AccessStep};
    use crate::core::{BindingId, FieldLabel, FieldSpelling, WritingModule};
    use crate::source::{SourceId, Span};

    struct PathFixture;

    impl PathFixture {
        fn field() -> AccessStep<usize> {
            let label = FieldLabel {
                name: "scores".into(),
                span: Span::new(SourceId::new(0), 0..1),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            };
            AccessStep::Field(BindingId::from_index(1), label)
        }

        fn index_field_map_key() -> AccessPath<usize> {
            AccessPath::new(vec![
                AccessStep::Index(1),
                Self::field(),
                AccessStep::MapKey(2),
            ])
        }
    }

    #[test]
    fn a_field_step_has_no_key() {
        let path = PathFixture::index_field_map_key();
        assert_eq!(path.keys().collect::<Vec<_>>(), [&1, &2]);
    }

    #[test]
    fn only_a_field_step_has_an_owner() {
        let path = PathFixture::index_field_map_key();
        let owners: Vec<_> = (path.steps().iter())
            .filter_map(AccessStep::field_owner)
            .collect();
        assert_eq!(owners, [BindingId::from_index(1)]);
    }

    #[test]
    fn a_step_into_a_container_reaches_the_type_part_of_its_values() {
        let path = PathFixture::index_field_map_key();
        let parts: Vec<_> = path.steps().iter().map(AccessStep::type_part).collect();
        assert_eq!(parts, [Some(0), None, Some(1)]);
    }

    #[test]
    fn a_map_key_is_no_index() {
        let path = PathFixture::index_field_map_key();
        assert_eq!(
            path.steps()
                .iter()
                .filter_map(AccessStep::index)
                .collect::<Vec<_>>(),
            [&1]
        );
    }

    #[test]
    fn a_converted_key_keeps_its_step() {
        let path = PathFixture::index_field_map_key().map_keys(|key| key * 10);
        assert!(matches!(
            path.steps(),
            [
                AccessStep::Index(10),
                AccessStep::Field(..),
                AccessStep::MapKey(20)
            ]
        ));
    }

    #[test]
    fn a_changed_key_changes_its_step() {
        let mut path = PathFixture::index_field_map_key();
        path.keys_mut().for_each(|key| *key += 1);
        assert_eq!(path.keys().collect::<Vec<_>>(), [&2, &3]);
    }

    #[test]
    fn a_refused_key_refuses_the_path() {
        let path = PathFixture::index_field_map_key();
        let refused = path.try_map_keys(|key| if *key == 2 { Err("refused") } else { Ok(*key) });
        assert_eq!(refused.err(), Some("refused"));
    }
}
