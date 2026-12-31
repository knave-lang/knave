use std::cell::OnceCell;
use std::rc::Rc;

use crate::core::{BindingArena, BindingId, ExprKind, Leaf, RustTemplate, TypeExprKind};
use crate::expand::{ExportedDefinitions, Program};
use crate::modules::EmbeddedModules;
use crate::types::collection_kind::CollectionKind;

#[derive(Default)]
pub struct KeyTraits {
    conversions: ExportedDefinitions,
    sorted: OnceCell<Rc<[BindingId]>>,
    hashed: OnceCell<Rc<[BindingId]>>,
}

impl KeyTraits {
    const INTO_SORTED_MAP: &'static str = "into-sorted-map";
    const INTO_HASH_MAP: &'static str = "into-hash-map";

    pub fn of(program: &Program) -> Self {
        let conversions = ExportedDefinitions::of(program, EmbeddedModules::MAP);
        Self {
            conversions: conversions.unwrap_or_default(),
            ..Self::default()
        }
    }

    pub fn of_map(&self, kind: CollectionKind, bindings: &BindingArena) -> Option<Rc<[BindingId]>> {
        let (traits, conversion) = match kind {
            CollectionKind::SortedMap => (&self.sorted, Self::INTO_SORTED_MAP),
            CollectionKind::HashMap => (&self.hashed, Self::INTO_HASH_MAP),
            CollectionKind::Vector | CollectionKind::Slice => return None,
        };
        let read = || self.stated_by(conversion, bindings);
        Some(Rc::clone(traits.get_or_init(read)))
    }

    fn stated_by(&self, conversion: &str, bindings: &BindingArena) -> Rc<[BindingId]> {
        let value = (self.conversions.value_named(conversion, bindings))
            .expect("the prelude defines the conversion into the map");
        let ExprKind::Leaf(Leaf::Rust(template)) = value.kind() else {
            panic!("the prelude writes the conversion into the map as a template");
        };
        Self::first_parameter_traits(template)
    }

    fn first_parameter_traits(template: &RustTemplate) -> Rc<[BindingId]> {
        let TypeExprKind::Where(parameters, _) = template.type_expr.kind() else {
            panic!("the conversion into the map is generic in its key");
        };
        let key = parameters.first().expect("a where names a parameter");
        key.bounds.iter().map(|bound| bound.binding).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::KeyTraits;
    use crate::core::BindingId;
    use crate::typed_fixtures::TypedSource;
    use crate::types::DefinitionGraph;
    use crate::types::collection_kind::CollectionKind;
    use crate::types::prelude_maps::PreludeMaps;

    struct KeyTraitsFixture {
        source: TypedSource,
    }

    impl KeyTraitsFixture {
        const NO_MAP: &str = "(defn main ())";
        const MAP_WITH_UNREAD_KEYS: &str = "(defn main ((sizes (hash-map int int))) sizes)";
        const SORTED_MAP_READ: &str = r#"(defn main () (prn (get (sorted-map "pear" 3) "pear")))"#;

        fn expand(text: &str) -> Self {
            let source = TypedSource::expand(text);
            Self { source }
        }

        fn traits(&self, maps: &PreludeMaps, kind: CollectionKind) -> Option<Rc<[BindingId]>> {
            maps.key_traits(kind, &self.source.program().bindings)
        }

        fn names(&self, kind: CollectionKind) -> Option<Vec<&str>> {
            let program = self.source.program();
            let traits = self.traits(&PreludeMaps::of(program), kind)?;
            let name = |binding: &BindingId| program.bindings.get(*binding).name();
            Some(traits.iter().map(name).collect())
        }

        fn assert_key_traits(&self) {
            assert_eq!(self.names(CollectionKind::SortedMap), Some(vec!["ord"]));
            assert_eq!(
                self.names(CollectionKind::HashMap),
                Some(vec!["hash", "eq"])
            );
        }

        fn kinds_read_by_a_check(&self) -> Vec<CollectionKind> {
            let graph = DefinitionGraph::of(self.source.program());
            self.source.check(&graph);
            let KeyTraits { sorted, hashed, .. } = graph.reach().maps().key_traits.as_ref();
            let sorted = sorted.get().map(|_| CollectionKind::SortedMap);
            let hashed = hashed.get().map(|_| CollectionKind::HashMap);
            sorted.into_iter().chain(hashed).collect()
        }
    }

    #[test]
    fn an_expanded_prelude_states_the_key_traits_of_each_map() {
        KeyTraitsFixture::expand(KeyTraitsFixture::NO_MAP).assert_key_traits();
    }

    #[test]
    fn a_saved_prelude_states_the_key_traits_of_each_map() {
        let source = TypedSource::expand_on_a_loaded_prelude(KeyTraitsFixture::NO_MAP);
        KeyTraitsFixture { source }.assert_key_traits();
    }

    #[test]
    fn a_sequence_has_no_key_traits() {
        let fixture = KeyTraitsFixture::expand(KeyTraitsFixture::NO_MAP);
        assert!(fixture.names(CollectionKind::Vector).is_none());
        assert!(fixture.names(CollectionKind::Slice).is_none());
    }

    #[test]
    fn a_program_on_a_saved_prelude_without_a_map_reads_no_key_traits() {
        let source = TypedSource::expand_on_a_loaded_prelude(KeyTraitsFixture::NO_MAP);
        assert!(
            KeyTraitsFixture { source }
                .kinds_read_by_a_check()
                .is_empty()
        );
    }

    #[test]
    fn a_map_with_unchecked_keys_reads_no_key_traits() {
        let source =
            TypedSource::expand_on_a_loaded_prelude(KeyTraitsFixture::MAP_WITH_UNREAD_KEYS);
        assert!(
            KeyTraitsFixture { source }
                .kinds_read_by_a_check()
                .is_empty()
        );
    }

    #[test]
    fn a_checked_key_reads_the_traits_of_its_map_alone() {
        let source = TypedSource::expand_on_a_loaded_prelude(KeyTraitsFixture::SORTED_MAP_READ);
        let read = KeyTraitsFixture { source }.kinds_read_by_a_check();
        assert!(read == [CollectionKind::SortedMap]);
    }

    #[test]
    fn copies_of_the_maps_share_the_key_traits_they_read() {
        let fixture = KeyTraitsFixture::expand(KeyTraitsFixture::NO_MAP);
        let maps = PreludeMaps::of(fixture.source.program());
        let copy = maps.clone();
        let kind = CollectionKind::SortedMap;
        let (first, second) = (fixture.traits(&maps, kind), fixture.traits(&copy, kind));
        assert!(Rc::ptr_eq(&first.unwrap(), &second.unwrap()));
    }
}
