use crate::types::rust_types::RustTypeTable;
use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub struct OpaqueTypes<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> OpaqueTypes<'a> {
    pub fn new(rust_types: &'a RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn occur_in(&self, ty: &Type) -> bool {
        self.is_opaque(ty) || (ty.parts().into_iter()).any(|part| self.occur_in(part))
    }

    pub fn is_opaque(&self, ty: &Type) -> bool {
        matches!(ty, Type::Named(binding, _) if self.rust_types.is_opaque(*binding))
    }
}

#[cfg(test)]
mod tests {
    use super::OpaqueTypes;
    use crate::core::BindingId;
    use crate::types::{RustType, RustTypeTable, Type};

    struct TypesFixture {
        rust_types: RustTypeTable,
    }

    impl TypesFixture {
        const ITERATOR: BindingId = BindingId::from_index(0);
        const VECTOR: BindingId = BindingId::from_index(1);

        fn new() -> Self {
            let mut rust_types = RustTypeTable::default();
            rust_types.add(
                Self::ITERATOR,
                RustType::spelled("impl Iterator<Item = {0}>"),
            );
            rust_types.add(Self::VECTOR, RustType::vector());
            Self { rust_types }
        }

        fn has_opaque(&self, ty: &Type) -> bool {
            OpaqueTypes::new(&self.rust_types).occur_in(ty)
        }
    }

    #[test]
    fn an_iterator_inside_a_vector_is_opaque() {
        let iterator = Type::Named(TypesFixture::ITERATOR, vec![Type::bool()]);
        let nested = Type::Named(TypesFixture::VECTOR, vec![iterator]);
        assert!(TypesFixture::new().has_opaque(&nested));
    }

    #[test]
    fn a_vector_of_booleans_holds_no_opaque_type() {
        let vector = Type::Named(TypesFixture::VECTOR, vec![Type::bool()]);
        assert!(!TypesFixture::new().has_opaque(&vector));
    }
}
