use super::generic_registry::GenericRegistry;
use super::mentioned_generics::MentionedGenerics;
use super::read_variables::ReadVariables;
use super::ty::{GenericParam, Type};

pub(super) struct SchemeGenerics<'c> {
    reads: ReadVariables<'c>,
    generics: &'c GenericRegistry,
}

impl<'c> SchemeGenerics<'c> {
    pub(super) fn new(reads: ReadVariables<'c>, generics: &'c GenericRegistry) -> Self {
        Self { reads, generics }
    }

    pub(super) fn mentioned_in(&self, inferred: &Type) -> Vec<GenericParam> {
        let mut mentioned = MentionedGenerics::of(inferred);
        (self.reads).add_generics(&mut mentioned, |id| self.generics.param(id));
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
    use crate::core::BindingId;
    use crate::types::fields::FieldTraitBindings;
    use crate::types::generic_registry::GenericRegistry;
    use crate::types::read_variables::ReadVariables;
    use crate::types::unifier::Unifier;
    use crate::types::{Bound, GenericParam, Type};

    const HAS_NAME: BindingId = BindingId::from_index(0);

    struct SchemeGenericsFixture {
        unifier: Unifier,
        field_traits: FieldTraitBindings,
        generics: GenericRegistry,
    }

    impl SchemeGenericsFixture {
        fn new() -> Self {
            let mut field_traits = FieldTraitBindings::default();
            field_traits.record("name".into(), HAS_NAME);
            Self {
                unifier: Unifier::default(),
                field_traits,
                generics: GenericRegistry::default(),
            }
        }

        fn declare(&mut self, name: &str, bounds: Vec<Bound>) -> GenericParam {
            self.generics.declare(name, bounds)
        }

        fn scheme_generics(&self) -> SchemeGenerics<'_> {
            let reads = ReadVariables::new(&self.field_traits, &self.unifier);
            SchemeGenerics::new(reads, &self.generics)
        }
    }

    #[test]
    fn lists_each_generic_the_type_mentions_and_each_field_read_it_reaches() {
        let mut fixture = SchemeGenericsFixture::new();
        let read = fixture.declare("B", Vec::new());
        let owner_bound = Bound::with_argument(HAS_NAME, Type::Generic(read.id));
        let owner = fixture.declare("A", vec![owner_bound]);
        fixture.declare("C", Vec::new());
        let generics = fixture
            .scheme_generics()
            .mentioned_in(&Type::Generic(owner.id));
        let names: Vec<&str> = generics.iter().map(|param| &*param.name).collect();
        assert_eq!(names, vec!["A", "B"]);
    }
}
