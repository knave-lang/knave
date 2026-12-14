use crate::core::{BindingArena, BindingId, CoreModule};
use crate::modules::EmbeddedModules;

pub struct HashMapExport;

impl HashMapExport {
    const NAME: &'static str = "hash-map";

    pub fn binding(modules: &[CoreModule], bindings: &BindingArena) -> Option<BindingId> {
        modules
            .iter()
            .filter(|module| module.path.as_str() == EmbeddedModules::TYPES)
            .find_map(|module| module.exports().binding_named(Self::NAME, bindings))
    }
}

#[cfg(test)]
mod tests {
    use crate::types::collection_kind::CollectionKind;
    use crate::types::declarations::DeclarationsFixture;

    struct HashMapFixture {
        declarations: DeclarationsFixture,
    }

    impl HashMapFixture {
        fn new() -> Self {
            Self {
                declarations: DeclarationsFixture::new("(defn main () (do))"),
            }
        }

        fn is_hash_map(&self, name: &str) -> bool {
            let binding = self.declarations.rust_type_named(name);
            let kind = self.declarations.types().rust_types().map_kind(binding);
            kind == Some(CollectionKind::HashMap)
        }
    }

    #[test]
    fn the_prelude_hash_map_is_the_hash_map() {
        assert!(HashMapFixture::new().is_hash_map("hash-map"));
    }

    #[test]
    fn the_prelude_sorted_map_is_no_hash_map() {
        assert!(!HashMapFixture::new().is_hash_map("sorted-map"));
    }
}
