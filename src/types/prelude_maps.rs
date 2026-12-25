mod prelude_map;

use std::rc::Rc;

use prelude_map::PreludeMap;

use crate::core::BindingId;
use crate::expand::Program;
use crate::modules::EmbeddedModules;
use crate::types::collection_kind::CollectionKind;

#[derive(Clone, Default)]
pub struct PreludeMaps {
    sorted: Option<PreludeMap>,
    hashed: Option<PreludeMap>,
}

impl PreludeMaps {
    const SORTED_MAP: &'static str = "sorted-map";
    const HASH_MAP: &'static str = "hash-map";
    const INTO_SORTED_MAP: &'static str = "into-sorted-map";
    const INTO_HASH_MAP: &'static str = "into-hash-map";

    pub fn of(program: &Program) -> Self {
        let map = |name, conversion| {
            let binding = program.export_named(EmbeddedModules::TYPES, name)?;
            let conversion = program.export_named(EmbeddedModules::MAP, conversion)?;
            Some(PreludeMap::built_by(binding, conversion, program))
        };
        Self {
            sorted: map(Self::SORTED_MAP, Self::INTO_SORTED_MAP),
            hashed: map(Self::HASH_MAP, Self::INTO_HASH_MAP),
        }
    }

    #[cfg(test)]
    pub(in crate::types) fn new(sorted: BindingId, hashed: BindingId) -> Self {
        Self {
            sorted: Some(PreludeMap::with_any_key(sorted)),
            hashed: Some(PreludeMap::with_any_key(hashed)),
        }
    }

    pub fn kind(&self, binding: BindingId) -> Option<CollectionKind> {
        let is_bound =
            |map: &Option<PreludeMap>| (map.as_ref()).is_some_and(|map| map.binding() == binding);
        if is_bound(&self.sorted) {
            Some(CollectionKind::SortedMap)
        } else if is_bound(&self.hashed) {
            Some(CollectionKind::HashMap)
        } else {
            None
        }
    }

    pub fn key_traits(&self, kind: CollectionKind) -> Option<Rc<[BindingId]>> {
        let map = match kind {
            CollectionKind::SortedMap => self.sorted.as_ref(),
            CollectionKind::HashMap => self.hashed.as_ref(),
            CollectionKind::Vector | CollectionKind::Slice => None,
        };
        map.map(PreludeMap::key_traits)
    }

    pub fn bindings(&self) -> impl Iterator<Item = BindingId> {
        (self.sorted.iter())
            .chain(&self.hashed)
            .map(PreludeMap::binding)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::BindingId;
    use crate::types::TypedSource;
    use crate::types::collection_kind::CollectionKind;
    use crate::types::declarations::DeclarationsFixture;
    use crate::types::prelude_maps::PreludeMaps;

    struct MapFixture {
        declarations: DeclarationsFixture,
    }

    impl MapFixture {
        fn new() -> Self {
            Self {
                declarations: DeclarationsFixture::new("(defn main () (do))"),
            }
        }

        fn kind(&self, name: &str) -> Option<CollectionKind> {
            let binding = self.declarations.rust_type_named(name);
            self.declarations.types().rust_types().maps().kind(binding)
        }
    }

    struct KeyTraitsFixture {
        source: TypedSource,
    }

    impl KeyTraitsFixture {
        const PROGRAM: &str = "(defn main ())";

        fn names(&self, kind: CollectionKind) -> Option<Vec<&str>> {
            let program = self.source.program();
            let traits = PreludeMaps::of(program).key_traits(kind)?;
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
    }

    #[test]
    fn an_expanded_prelude_states_the_key_traits_of_each_map() {
        let source = TypedSource::expand(KeyTraitsFixture::PROGRAM);
        KeyTraitsFixture { source }.assert_key_traits();
    }

    #[test]
    fn a_saved_prelude_states_the_key_traits_of_each_map() {
        let source = TypedSource::expand_on_a_loaded_prelude(KeyTraitsFixture::PROGRAM);
        KeyTraitsFixture { source }.assert_key_traits();
    }

    #[test]
    fn a_sequence_has_no_key_traits() {
        let source = TypedSource::expand(KeyTraitsFixture::PROGRAM);
        let fixture = KeyTraitsFixture { source };
        assert!(fixture.names(CollectionKind::Vector).is_none());
        assert!(fixture.names(CollectionKind::Slice).is_none());
    }

    #[test]
    fn the_prelude_hash_map_is_a_hash_map() {
        assert!(MapFixture::new().kind("hash-map") == Some(CollectionKind::HashMap));
    }

    #[test]
    fn the_prelude_sorted_map_is_a_sorted_map() {
        assert!(MapFixture::new().kind("sorted-map") == Some(CollectionKind::SortedMap));
    }

    #[test]
    fn the_prelude_vector_is_no_map() {
        assert!(MapFixture::new().kind("vec").is_none());
    }
}
