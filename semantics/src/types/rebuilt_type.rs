use super::ty::Type;

pub struct RebuiltType;

impl RebuiltType {
    pub fn with_each_part(whole: &Type, rebuild: impl Fn(&Type) -> Type) -> Type {
        match whole {
            Type::Named(binding, arguments) => {
                Type::Named(*binding, arguments.iter().map(rebuild).collect())
            }
            Type::Function(kind, parameters, result) => Type::Function(
                *kind,
                parameters.iter().map(&rebuild).collect(),
                Box::new(rebuild(result)),
            ),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(rebuild(inner))),
            Type::Mut(lifetime, inner) => Type::Mut(*lifetime, Box::new(rebuild(inner))),
            Type::Var(_) | Type::Generic(_) | Type::Primitive(_) | Type::TraitObject(_) => {
                whole.clone()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RebuiltType;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::ty::Type;

    struct SwapFixture;

    impl SwapFixture {
        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn swapped(whole: &Type) -> Type {
            RebuiltType::with_each_part(whole, |_| Type::bool())
        }
    }

    #[test]
    fn each_argument_of_a_named_type_is_rebuilt() {
        let named = |argument| Type::Named(BindingId::from_index(0), vec![argument]);
        let whole = named(SwapFixture::number());
        assert_eq!(SwapFixture::swapped(&whole), named(Type::bool()));
    }

    #[test]
    fn the_parameters_and_the_result_of_a_function_are_rebuilt() {
        let function =
            |part: Type| Type::Function(ClosureKind::Fn, vec![part.clone()], Box::new(part));
        let whole = function(SwapFixture::number());
        assert_eq!(SwapFixture::swapped(&whole), function(Type::bool()));
    }

    #[test]
    fn the_referent_of_each_borrow_is_rebuilt() {
        for borrow in [Type::shared, Type::mutable] {
            let whole = borrow(SwapFixture::number());
            assert_eq!(SwapFixture::swapped(&whole), borrow(Type::bool()));
        }
    }

    #[test]
    fn a_type_without_parts_stays_as_it_is() {
        let whole = SwapFixture::number();
        assert_eq!(SwapFixture::swapped(&whole), whole);
    }
}
