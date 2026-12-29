use super::mentioned_generics::MentionedGenerics;
use super::read_variables::ReadVariables;
use crate::types::generic_registry::GenericRegistry;
use crate::types::ty::{GenericParam, Type};

pub(in crate::types) struct SchemeGenerics<'c> {
    reads: ReadVariables<'c>,
    generics: &'c GenericRegistry,
}

impl<'c> SchemeGenerics<'c> {
    pub(in crate::types) fn new(reads: ReadVariables<'c>, generics: &'c GenericRegistry) -> Self {
        Self { reads, generics }
    }

    pub(in crate::types) fn mentioned_in(&self, inferred: &Type) -> Vec<GenericParam> {
        let mut mentioned = MentionedGenerics::of(inferred);
        self.reads.add_generics(&mut mentioned);
        mentioned
            .into_ids()
            .into_iter()
            .filter_map(|id| self.generics.param(id).cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::SchemeGenerics;
    use crate::types::generalization::read_variables_fixture::ReadVariablesFixture;
    use crate::types::{Bound, Type};

    struct SchemeGenericsFixture {
        reads: ReadVariablesFixture,
    }

    impl SchemeGenericsFixture {
        fn new() -> Self {
            Self {
                reads: ReadVariablesFixture::new(),
            }
        }

        fn scheme_generics(&self) -> SchemeGenerics<'_> {
            SchemeGenerics::new(self.reads.read_variables(), self.reads.generics())
        }
    }

    #[test]
    fn lists_each_generic_the_type_mentions_and_each_field_read_it_reaches() {
        let mut fixture = SchemeGenericsFixture::new();
        let read = fixture.reads.declare("B", Vec::new());
        let owner_bound =
            Bound::with_argument(ReadVariablesFixture::HAS_NAME, Type::Generic(read.id));
        let owner = fixture.reads.declare("A", vec![owner_bound]);
        fixture.reads.declare("C", Vec::new());
        let generics = fixture
            .scheme_generics()
            .mentioned_in(&Type::Generic(owner.id));
        let names: Vec<&str> = generics.iter().map(|param| &*param.name).collect();
        assert_eq!(names, vec!["A", "B"]);
    }
}
