use super::TypeShape;
use crate::types::ty::Type;
use crate::types::typed::{Borrow, TypedArgument, TypedExprKind};

pub(super) struct EmittedArgument<'e> {
    argument: &'e TypedArgument,
    value: Type,
}

impl<'e> EmittedArgument<'e> {
    pub(super) fn new(argument: &'e TypedArgument, value: Type) -> Self {
        Self { argument, value }
    }

    pub(super) fn passed(&self) -> Type {
        let value = self.value.clone();
        match self.argument.borrow {
            Borrow::Deref(levels) | Borrow::Collapse(levels) => {
                TypeShape::of(&value).referent_at(levels).clone()
            }
            Borrow::Shared if self.argument.lends_its_value() => Type::shared(value),
            Borrow::Mutable if self.argument.lends_its_value() => Type::mutable(value),
            _ => value,
        }
    }

    pub(super) fn passed_for_a_member(&self) -> Type {
        (0..self.written_borrows()).fold(self.passed(), |passed, _| match passed {
            Type::Ref(_, lent) | Type::Mut(_, lent) if lent.is_reference() => *lent,
            passed => passed,
        })
    }

    fn written_borrows(&self) -> usize {
        let borrowed =
            std::iter::successors(Some(&self.argument.value), |value| match &value.kind {
                TypedExprKind::Borrow(_, lent) => Some(lent.as_ref()),
                _ => None,
            });
        borrowed.skip(1).count() + usize::from(self.argument.lends_its_value())
    }
}

#[cfg(test)]
mod tests {
    use super::EmittedArgument;
    use crate::core::{Literal, ReferenceKind};
    use crate::source::{SourceId, Span};
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct ArgumentFixture;

    impl ArgumentFixture {
        fn passed(checked: Type, emitted: Type, borrow: Borrow) -> Type {
            let value = Self::value(checked);
            EmittedArgument::new(&TypedArgument { value, borrow }, emitted).passed()
        }

        fn written_borrow_passed_for_a_member(emitted: Type) -> Type {
            let lent = Box::new(Self::value(Type::unit()));
            let value = TypedExpr {
                kind: TypedExprKind::Borrow(ReferenceKind::Shared, lent),
                ..Self::value(Type::shared(Type::unit()))
            };
            let borrow = Borrow::None;
            EmittedArgument::new(&TypedArgument { value, borrow }, emitted).passed_for_a_member()
        }

        fn value(ty: Type) -> TypedExpr {
            TypedExpr {
                ty,
                span: Span::new(SourceId::new(0), 0..0),
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
            }
        }
    }

    #[test]
    fn a_lent_value_is_passed_behind_one_more_reference_than_it_emits() {
        let emitted = Type::shared(Type::unit());
        let shared = ArgumentFixture::passed(Type::unit(), emitted.clone(), Borrow::Shared);
        let mutable = ArgumentFixture::passed(Type::unit(), emitted.clone(), Borrow::Mutable);
        assert_eq!(shared, Type::shared(emitted.clone()));
        assert_eq!(mutable, Type::mutable(emitted));
    }

    #[test]
    fn a_value_checked_as_a_reference_is_passed_as_it_is() {
        let shared = Type::shared(Type::unit());
        let mutable = Type::mutable(Type::unit());
        for (reference, borrow) in [
            (&shared, Borrow::Shared),
            (&shared, Borrow::None),
            (&mutable, Borrow::Shared),
            (&mutable, Borrow::Mutable),
            (&mutable, Borrow::None),
        ] {
            let passed = ArgumentFixture::passed(reference.clone(), reference.clone(), borrow);
            assert_eq!(&passed, reference);
        }
    }

    #[test]
    fn a_shared_reference_lent_to_change_is_passed_behind_one_more_reference() {
        let shared = Type::shared(Type::unit());
        let passed = ArgumentFixture::passed(shared.clone(), shared.clone(), Borrow::Mutable);
        assert_eq!(passed, Type::mutable(shared));
    }

    #[test]
    fn a_dereferenced_argument_loses_its_layers() {
        let nested = Type::shared(Type::shared(Type::unit()));
        let passed = |borrow| ArgumentFixture::passed(nested.clone(), nested.clone(), borrow);
        assert_eq!(passed(Borrow::Deref(2)), Type::unit());
        assert_eq!(passed(Borrow::Collapse(1)), Type::shared(Type::unit()));
    }

    #[test]
    fn a_member_read_drops_a_written_borrow_of_a_reference() {
        let once = Type::shared(Type::unit());
        let twice = Type::shared(once.clone());
        let passed = ArgumentFixture::written_borrow_passed_for_a_member;
        assert_eq!(passed(twice), once);
        assert_eq!(passed(once.clone()), once);
    }
}
