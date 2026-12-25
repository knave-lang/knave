use crate::types::{Lifetime, SingleInstantiations, Type};

pub struct SeparateBorrows<'p> {
    instantiations: &'p SingleInstantiations,
}

impl<'p> SeparateBorrows<'p> {
    pub fn new(instantiations: &'p SingleInstantiations) -> Self {
        Self { instantiations }
    }

    pub fn exist_in(&self, signature: &Type) -> bool {
        match signature {
            Type::Generic(generic) => self.instantiations.type_of(*generic).is_none(),
            Type::Ref(Lifetime::Written(_), _) | Type::Mut(Lifetime::Written(_), _) => true,
            Type::Ref(_, inner) | Type::Mut(_, inner) => self.exist_in(inner),
            Type::Named(_, arguments) => self.exist_in_any(arguments),
            Type::Function(_, parameters, result) => {
                self.exist_in_any(parameters) || self.exist_in(result)
            }
            Type::Primitive(_) | Type::TraitObject(_) | Type::Var(_) => false,
        }
    }

    fn exist_in_any(&self, types: &[Type]) -> bool {
        types.iter().any(|ty| self.exist_in(ty))
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::{FxHashMap, FxHashSet};

    use super::SeparateBorrows;
    use crate::core::{BindingId, ClosureKind};
    use crate::types::{GenericId, Lifetime, SingleInstantiations, Type};

    struct BorrowsFixture {
        instantiations: SingleInstantiations,
    }

    impl BorrowsFixture {
        const NAME: u32 = 0;
        const LIFETIME: u32 = 1;

        fn new() -> Self {
            let settled = (GenericId::new(0), Type::str_ref());
            Self {
                instantiations: SingleInstantiations::new(
                    FxHashMap::from_iter([settled]),
                    FxHashSet::default(),
                ),
            }
        }

        fn settled() -> Type {
            Type::Generic(GenericId::new(0))
        }

        fn variable() -> Type {
            Type::Generic(GenericId::new(1))
        }

        fn function(parameter: Type, result: Type) -> Type {
            Type::Function(ClosureKind::Fn, vec![parameter], Box::new(result))
        }

        fn exist_in(&self, ty: &Type) -> bool {
            SeparateBorrows::new(&self.instantiations).exist_in(ty)
        }
    }

    #[test]
    fn a_variable_separates_borrows_in_each_place_of_a_signature() {
        let fixture = BorrowsFixture::new();
        let variable = BorrowsFixture::variable;
        let named = Type::Named(
            BindingId::from_index(BorrowsFixture::NAME),
            vec![variable()],
        );
        for ty in [
            variable(),
            Type::shared(variable()),
            named,
            BorrowsFixture::function(variable(), Type::unit()),
            BorrowsFixture::function(Type::unit(), variable()),
        ] {
            assert!(fixture.exist_in(&ty), "{ty:?}");
        }
    }

    #[test]
    fn a_written_lifetime_separates_borrows() {
        let written = Lifetime::Written(BindingId::from_index(BorrowsFixture::LIFETIME));
        let fixture = BorrowsFixture::new();
        assert!(fixture.exist_in(&Type::Ref(written, Box::new(Type::unit()))));
        assert!(fixture.exist_in(&Type::Mut(written, Box::new(Type::unit()))));
    }

    #[test]
    fn a_variable_of_one_instantiation_separates_nothing() {
        let settled = BorrowsFixture::settled();
        let function = BorrowsFixture::function(settled, Type::str_ref());
        assert!(!BorrowsFixture::new().exist_in(&function));
    }
}
