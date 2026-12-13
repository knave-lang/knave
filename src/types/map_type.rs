use super::collection_kind::CollectionKind;
use super::rust_types::RustTypeTable;
use super::ty::Type;

pub struct MapType<'t> {
    kind: CollectionKind,
    key: &'t Type,
    value: &'t Type,
}

impl<'t> MapType<'t> {
    pub fn of(ty: &'t Type, rust_types: &RustTypeTable) -> Option<Self> {
        let Type::Named(binding, arguments) = ty else {
            return None;
        };
        let kind = if rust_types.is_sorted_map(*binding) {
            CollectionKind::SortedMap
        } else if rust_types.is_hash_map(*binding) {
            CollectionKind::HashMap
        } else {
            return None;
        };
        let [key, value] = arguments.as_slice() else {
            return None;
        };
        Some(Self { kind, key, value })
    }

    pub fn kind(&self) -> CollectionKind {
        self.kind
    }

    pub fn key(&self) -> &'t Type {
        self.key
    }

    pub fn value(&self) -> &'t Type {
        self.value
    }
}

#[cfg(test)]
mod tests {
    use super::{CollectionKind, Type};
    use crate::types::forms::collection_fixtures::CollectionFixtures;

    #[test]
    fn a_hash_map_type_names_its_key_and_value() {
        let fixtures = CollectionFixtures::new();
        let map = CollectionFixtures::map();
        let found = fixtures.map_type_of(&map).expect("a map");
        assert!(found.kind() == CollectionKind::HashMap);
        assert_eq!(found.key(), &CollectionFixtures::key());
        assert_eq!(found.value(), &Type::bool());
    }

    #[test]
    fn a_sorted_map_type_is_a_sorted_map() {
        let fixtures = CollectionFixtures::new();
        let map = CollectionFixtures::sorted_map();
        let found = fixtures.map_type_of(&map).expect("a map");
        assert!(found.kind() == CollectionKind::SortedMap);
    }

    #[test]
    fn a_vector_a_primitive_and_a_map_missing_its_value_are_no_map_types() {
        let fixtures = CollectionFixtures::new();
        let vector = CollectionFixtures::vector_of(CollectionFixtures::element());
        let short = CollectionFixtures::map_missing_its_value();
        assert!(fixtures.map_type_of(&vector).is_none());
        assert!(fixtures.map_type_of(&Type::bool()).is_none());
        assert!(fixtures.map_type_of(&short).is_none());
    }
}
