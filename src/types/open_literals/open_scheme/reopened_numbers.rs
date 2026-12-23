use crate::types::open_literals::LiteralKind;
use crate::types::ty::{Type, TypeVar};

#[derive(Default)]
pub(in crate::types) struct ReopenedNumbers {
    count: usize,
}

impl ReopenedNumbers {
    pub(in crate::types) fn reopen(&mut self, ty: &Type) -> Type {
        match ty {
            Type::Primitive(primitive) if LiteralKind::Integer.accepts(*primitive) => self.next(),
            Type::Named(binding, arguments) => Type::Named(*binding, self.reopen_all(arguments)),
            Type::Function(kind, parameters, result) => Type::Function(
                *kind,
                self.reopen_all(parameters),
                Box::new(self.reopen(result)),
            ),
            Type::Ref(lifetime, inner) => Type::Ref(*lifetime, Box::new(self.reopen(inner))),
            Type::Mut(lifetime, inner) => Type::Mut(*lifetime, Box::new(self.reopen(inner))),
            _ => ty.clone(),
        }
    }

    pub(in crate::types) fn into_variables(self) -> Vec<TypeVar> {
        (0..self.count).map(TypeVar::new).collect()
    }

    fn reopen_all(&mut self, types: &[Type]) -> Vec<Type> {
        types.iter().map(|ty| self.reopen(ty)).collect()
    }

    fn next(&mut self) -> Type {
        let variable = TypeVar::new(self.count);
        self.count += 1;
        Type::Var(variable)
    }
}

#[cfg(test)]
mod tests {
    use super::ReopenedNumbers;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::ty::{Type, TypeVar};

    struct ReopenFixture;

    impl ReopenFixture {
        const LIST: BindingId = BindingId::from_index(0);

        fn number() -> Type {
            Type::Primitive(PrimitiveType::U8)
        }

        fn first() -> Type {
            Type::Var(TypeVar::new(0))
        }

        fn reopened(ty: &Type) -> Type {
            ReopenedNumbers::default().reopen(ty)
        }

        fn reopens_within(wrap: impl Fn(Type) -> Type) -> bool {
            Self::reopened(&wrap(Self::number())) == wrap(Self::first())
        }
    }

    #[test]
    fn a_number_type_reopens_wherever_it_stands() {
        let named = |item| Type::Named(ReopenFixture::LIST, vec![item]);
        let function = |item| Type::Function(ClosureKind::Fn, vec![item], Type::unit().into());
        assert!(ReopenFixture::reopens_within(|item| item));
        assert!(ReopenFixture::reopens_within(named));
        assert!(ReopenFixture::reopens_within(function));
        assert!(ReopenFixture::reopens_within(Type::shared));
        assert!(ReopenFixture::reopens_within(Type::mutable));
    }

    #[test]
    fn each_number_type_gets_its_own_variable() {
        let mut numbers = ReopenedNumbers::default();
        let number = ReopenFixture::number();
        assert_ne!(numbers.reopen(&number), numbers.reopen(&number));
        assert_eq!(numbers.into_variables().len(), 2);
    }

    #[test]
    fn a_type_that_is_no_number_stays() {
        assert_eq!(ReopenFixture::reopened(&Type::bool()), Type::bool());
    }
}
