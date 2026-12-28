use crate::core::{BindingId, PathStep, PrimitiveType};
use crate::types::collection::Collection;
use crate::types::fields::{AccessPath, AccessStep};
use crate::types::forms::walked_key::WalkedKey;
use crate::types::map_type::MapType;
use crate::types::positional_read::{PairPart, PositionalRead};
use crate::types::prelude_maps::PreludeMaps;
use crate::types::rust_types::{RustType, RustTypeTable};
use crate::types::ty::Type;

pub(in crate::types) struct CollectionFixtures {
    rust_types: RustTypeTable,
}

impl CollectionFixtures {
    const MAP: BindingId = BindingId::from_index(1);
    const VECTOR: BindingId = BindingId::from_index(2);
    const SLICE: BindingId = BindingId::from_index(3);
    const PAIR: BindingId = BindingId::from_index(4);
    const SORTED_MAP: BindingId = BindingId::from_index(5);
    const HASH_MAP_TEMPLATE: &str = "std::collections::HashMap<{0}, {1}>";
    const SORTED_MAP_TEMPLATE: &str = "std::collections::BTreeMap<{0}, {1}>";

    pub(in crate::types) fn new() -> Self {
        let mut rust_types = RustTypeTable::default();
        rust_types.add(Self::MAP, RustType::spelled(Self::HASH_MAP_TEMPLATE));
        rust_types.add(Self::VECTOR, RustType::vector());
        rust_types.add(Self::SLICE, RustType::spelled(RustType::SLICE_TEMPLATE));
        rust_types.add(Self::PAIR, RustType::pair());
        rust_types.add(
            Self::SORTED_MAP,
            RustType::spelled(Self::SORTED_MAP_TEMPLATE),
        );
        rust_types.record_maps(PreludeMaps::new(Self::SORTED_MAP, Self::MAP));
        Self { rust_types }
    }

    pub(in crate::types) fn collection_of(&self, ty: &Type) -> Option<Collection> {
        Collection::of(ty, &self.rust_types)
    }

    pub(in crate::types) fn collection_of_referent(&self, ty: &Type) -> Option<Collection> {
        Collection::of_referent(ty, &self.rust_types)
    }

    pub(in crate::types) fn map_type_of<'t>(&self, ty: &'t Type) -> Option<MapType<'t>> {
        MapType::of(ty, &self.rust_types)
    }

    pub(in crate::types) fn map_missing_its_value() -> Type {
        Type::Named(Self::MAP, vec![Self::key()])
    }

    pub(in crate::types) fn sorted_map() -> Type {
        Type::Named(Self::SORTED_MAP, vec![Self::key(), Type::bool()])
    }

    pub(in crate::types) fn pair_of(first: Type, second: Type) -> Type {
        Type::Named(Self::PAIR, vec![first, second])
    }

    pub(in crate::types) fn pair_part(
        &self,
        read: &PositionalRead,
        pair: &Type,
    ) -> Option<PairPart> {
        read.pair_part(pair, &self.rust_types)
    }

    pub(in crate::types) fn collection(&self, ty: &Type) -> Collection {
        self.collection_of_referent(ty)
            .unwrap_or_else(|| panic!("the fixture types name collections"))
    }

    pub(in crate::types) fn access_along<'e>(
        &self,
        steps: &'e [PathStep],
        base: &Type,
    ) -> AccessPath<WalkedKey<'e>> {
        let mut map = Some(self.collection(base)).filter(Collection::is_map);
        let mut access: Vec<_> = (steps.iter().rev().filter_map(PathStep::key))
            .map(|written| match map.take() {
                Some(map) => AccessStep::MapKey(WalkedKey {
                    written,
                    map: Some(map),
                }),
                None => AccessStep::Index(WalkedKey { written, map: None }),
            })
            .collect();
        access.reverse();
        AccessPath::new(access)
    }

    pub(in crate::types) fn map() -> Type {
        Type::Named(Self::MAP, vec![Self::key(), Type::bool()])
    }

    pub(in crate::types) fn key() -> Type {
        Type::Primitive(PrimitiveType::Str)
    }

    pub(in crate::types) fn vector_of(element: Type) -> Type {
        Type::Named(Self::VECTOR, vec![element])
    }

    pub(in crate::types) fn nested_vector_of(depth: usize, element: &Type) -> Type {
        (0..depth).fold(element.clone(), |ty, _| Self::vector_of(ty))
    }

    pub(in crate::types) fn slice_of(element: Type) -> Type {
        Type::Named(Self::SLICE, vec![element])
    }

    pub(in crate::types) fn element() -> Type {
        Type::Primitive(PrimitiveType::U8)
    }
}

impl Default for CollectionFixtures {
    fn default() -> Self {
        Self::new()
    }
}
