use super::RustTypeTable;
use crate::types::ty::Type;

#[derive(Clone, Copy)]
pub struct RustDefinedTypes<'a> {
    rust_types: &'a RustTypeTable,
}

impl<'a> RustDefinedTypes<'a> {
    pub fn new(rust_types: &'a RustTypeTable) -> Self {
        Self { rust_types }
    }

    pub fn include(&self, ty: &Type) -> bool {
        match ty {
            Type::Primitive(_) | Type::Function(..) => true,
            Type::Named(binding, _) => self.rust_types.get(*binding).is_some(),
            Type::Ref(_, referent) | Type::Mut(_, referent) => self.include(referent),
            Type::Var(_) | Type::Generic(_) | Type::TraitObject(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RustDefinedTypes;
    use crate::core::BindingId;
    use crate::types::{ClosureKind, RustType, RustTypeTable, Type};

    struct TypesFixture {
        rust_types: RustTypeTable,
    }

    impl TypesFixture {
        const VECTOR: BindingId = BindingId::from_index(0);
        const STRUCT: BindingId = BindingId::from_index(1);
        const TRAIT: BindingId = BindingId::from_index(2);

        fn new() -> Self {
            let mut rust_types = RustTypeTable::default();
            rust_types.add(Self::VECTOR, RustType::vector());
            Self { rust_types }
        }

        fn includes(&self, ty: &Type) -> bool {
            RustDefinedTypes::new(&self.rust_types).include(ty)
        }

        fn structure() -> Type {
            Type::Named(Self::STRUCT, Vec::new())
        }
    }

    #[test]
    fn a_built_in_type_and_a_named_rust_type_are_defined_by_rust() {
        let vector = Type::Named(TypesFixture::VECTOR, vec![TypesFixture::structure()]);
        let function = Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Type::bool()));
        for ty in [Type::bool(), function, vector] {
            assert!(TypesFixture::new().includes(&ty), "{ty:?}");
        }
    }

    #[test]
    fn a_type_of_the_program_and_a_trait_object_are_not_defined_by_rust() {
        for ty in [
            TypesFixture::structure(),
            Type::TraitObject(TypesFixture::TRAIT),
        ] {
            assert!(!TypesFixture::new().includes(&ty), "{ty:?}");
        }
    }

    #[test]
    fn a_reference_takes_the_answer_of_its_referent() {
        let types = TypesFixture::new();
        for reference in [Type::shared, Type::mutable] {
            assert!(types.includes(&reference(Type::bool())));
            assert!(!types.includes(&reference(TypesFixture::structure())));
        }
    }
}
