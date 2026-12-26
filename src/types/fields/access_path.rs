use crate::core::{BindingId, FieldLabel};

#[derive(Clone, Debug, Default)]
pub struct AccessPath {
    steps: Vec<AccessStep>,
}

#[derive(Clone, Debug)]
pub enum AccessStep {
    Field(BindingId, FieldLabel),
    Index,
    MapKey,
}

impl AccessPath {
    pub fn new(steps: Vec<AccessStep>) -> Self {
        Self { steps }
    }

    pub fn steps(&self) -> &[AccessStep] {
        &self.steps
    }

    pub fn is_the_whole_place(&self) -> bool {
        self.steps.is_empty()
    }

    pub fn enters_a_field(&self) -> bool {
        (self.steps.iter()).any(|step| matches!(step, AccessStep::Field(..)))
    }

    pub fn with_keys<'p, K>(
        &'p self,
        keys: impl IntoIterator<Item = K> + 'p,
    ) -> impl Iterator<Item = (&'p AccessStep, Option<K>)> + 'p
    where
        K: 'p,
    {
        let mut keys = keys.into_iter();
        (self.steps.iter()).map(move |step| match step {
            AccessStep::Field(..) => (step, None),
            AccessStep::Index | AccessStep::MapKey => (step, keys.next()),
        })
    }

    pub fn indexes<'p, K: 'p>(
        &'p self,
        keys: impl IntoIterator<Item = K> + 'p,
    ) -> impl Iterator<Item = K> + 'p {
        self.with_keys(keys)
            .filter(|(step, _)| matches!(step, AccessStep::Index))
            .filter_map(|(_, key)| key)
    }
}

#[cfg(test)]
mod tests {
    use super::{AccessPath, AccessStep};
    use crate::core::{BindingId, FieldLabel, FieldSpelling, WritingModule};
    use crate::source::{SourceId, Span};

    struct PathFixture;

    impl PathFixture {
        fn field() -> AccessStep {
            let label = FieldLabel {
                name: "scores".into(),
                span: Span::new(SourceId::new(0), 0..1),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            };
            AccessStep::Field(BindingId::from_index(1), label)
        }

        fn index_field_map_key() -> AccessPath {
            AccessPath::new(vec![AccessStep::Index, Self::field(), AccessStep::MapKey])
        }
    }

    #[test]
    fn a_field_step_takes_no_key() {
        let path = PathFixture::index_field_map_key();
        let keys: Vec<_> = path.with_keys([1, 2]).map(|(_, key)| key).collect();
        assert_eq!(keys, [Some(1), None, Some(2)]);
    }

    #[test]
    fn a_map_key_is_no_index() {
        let path = PathFixture::index_field_map_key();
        assert_eq!(path.indexes([1, 2]).collect::<Vec<_>>(), [1]);
    }
}
