mod key_traits;

use std::rc::Rc;

use key_traits::KeyTraits;

use crate::core::{BindingArena, BindingId};
use crate::expand::Program;
use crate::modules::EmbeddedModules;
use crate::types::collection_kind::CollectionKind;

#[derive(Clone, Default)]
pub struct PreludeMaps {
    sorted: Option<BindingId>,
    hashed: Option<BindingId>,
    key_traits: Rc<KeyTraits>,
}

impl PreludeMaps {
    const SORTED_MAP: &'static str = "sorted-map";
    const HASH_MAP: &'static str = "hash-map";

    pub fn of(program: &Program) -> Self {
        let export = |name| program.export_named(EmbeddedModules::TYPES, name);
        Self {
            sorted: export(Self::SORTED_MAP),
            hashed: export(Self::HASH_MAP),
            key_traits: Rc::new(KeyTraits::of(program)),
        }
    }

    #[cfg(test)]
    pub(in crate::types) fn new(sorted: BindingId, hashed: BindingId) -> Self {
        Self {
            sorted: Some(sorted),
            hashed: Some(hashed),
            key_traits: Rc::default(),
        }
    }

    pub fn kind(&self, binding: BindingId) -> Option<CollectionKind> {
        if self.sorted == Some(binding) {
            Some(CollectionKind::SortedMap)
        } else if self.hashed == Some(binding) {
            Some(CollectionKind::HashMap)
        } else {
            None
        }
    }

    pub fn key_traits(
        &self,
        kind: CollectionKind,
        bindings: &BindingArena,
    ) -> Option<Rc<[BindingId]>> {
        self.key_traits.of_map(kind, bindings)
    }

    pub fn bindings(&self) -> impl Iterator<Item = BindingId> {
        self.sorted.into_iter().chain(self.hashed)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::collection_kind::CollectionKind;
    use crate::types::declarations::DeclarationsFixture;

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
