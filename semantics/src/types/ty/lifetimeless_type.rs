use std::iter;

use super::Type;

pub struct LifetimelessType<'t>(pub &'t Type);

impl PartialEq for LifetimelessType<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (self.0, other.0) {
            (Type::Ref(_, inner), Type::Ref(_, other))
            | (Type::Mut(_, inner), Type::Mut(_, other)) => Self(inner) == Self(other),
            (Type::Named(name, parts), Type::Named(other_name, others)) => {
                name == other_name && Self::are_equal(parts, others)
            }
            (
                Type::Function(kind, parameters, result),
                Type::Function(other_kind, others, other),
            ) => {
                kind == other_kind
                    && Self::are_equal(parameters, others)
                    && Self(result) == Self(other)
            }
            (own, other) => own == other,
        }
    }
}

impl LifetimelessType<'_> {
    fn are_equal(parts: &[Type], others: &[Type]) -> bool {
        parts.len() == others.len()
            && iter::zip(parts, others)
                .all(|(part, other)| LifetimelessType(part) == LifetimelessType(other))
    }
}

#[cfg(test)]
mod tests {
    use super::LifetimelessType;
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::types::{Lifetime, Type};

    struct Written;

    impl Written {
        const NAME: BindingId = BindingId::from_index(1);

        fn reference(referent: Type) -> Type {
            Type::Ref(
                Lifetime::written(BindingId::from_index(2)),
                Box::new(referent),
            )
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn are_equal(first: &Type, second: &Type) -> bool {
            LifetimelessType(first) == LifetimelessType(second)
        }
    }

    #[test]
    fn a_written_lifetime_does_not_tell_two_types_apart() {
        let written = Type::Function(
            ClosureKind::Fn,
            vec![Type::Named(
                Written::NAME,
                vec![Written::reference(Written::number())],
            )],
            Box::new(Written::reference(Written::number())),
        );
        assert!(Written::are_equal(
            &written,
            &written.without_written_lifetimes()
        ));
        assert_ne!(written, written.without_written_lifetimes());
    }

    #[test]
    fn a_shared_and_a_mutable_reference_differ() {
        let mutable = Type::mutable(Written::number());
        assert!(!Written::are_equal(
            &Type::shared(Written::number()),
            &mutable
        ));
        assert!(Written::are_equal(&mutable, &mutable));
    }

    #[test]
    fn a_name_its_parts_and_their_number_each_matter() {
        let named = |name, parts| Type::Named(name, parts);
        let one = named(Written::NAME, vec![Written::number()]);
        assert!(!Written::are_equal(
            &one,
            &named(BindingId::from_index(3), vec![Written::number()])
        ));
        assert!(!Written::are_equal(
            &one,
            &named(Written::NAME, vec![Type::str_ref()])
        ));
        assert!(!Written::are_equal(&one, &named(Written::NAME, Vec::new())));
    }

    #[test]
    fn the_kind_the_parameters_and_the_result_of_a_function_each_matter() {
        let function =
            |kind, parameter, result| Type::Function(kind, vec![parameter], Box::new(result));
        let number = Written::number;
        let one = function(ClosureKind::Fn, number(), number());
        assert!(!Written::are_equal(
            &one,
            &function(ClosureKind::FnMut, number(), number())
        ));
        assert!(!Written::are_equal(
            &one,
            &function(ClosureKind::Fn, Type::str_ref(), number())
        ));
        assert!(!Written::are_equal(
            &one,
            &function(ClosureKind::Fn, number(), Type::str_ref())
        ));
    }
}
