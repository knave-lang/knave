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

    pub(super) fn passed_to_a_template(&self) -> Type {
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
    use crate::core::Literal;
    use crate::source::{SourceId, Span};
    use crate::types::ty::Type;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct ArgumentFixture;

    impl ArgumentFixture {
        fn passed(checked: Type, emitted: Type, borrow: Borrow) -> Type {
            let value = TypedExpr {
                ty: checked,
                span: Span::new(SourceId::new(0), 0..0),
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
            };
            EmittedArgument::new(&TypedArgument { value, borrow }, emitted).passed()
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
        for reference in [Type::shared(Type::unit()), Type::mutable(Type::unit())] {
            for borrow in [Borrow::Shared, Borrow::Mutable, Borrow::None] {
                let passed = ArgumentFixture::passed(reference.clone(), reference.clone(), borrow);
                assert_eq!(passed, reference);
            }
        }
    }

    #[test]
    fn a_dereferenced_argument_loses_its_layers() {
        let nested = Type::shared(Type::shared(Type::unit()));
        let passed = |borrow| ArgumentFixture::passed(nested.clone(), nested.clone(), borrow);
        assert_eq!(passed(Borrow::Deref(2)), Type::unit());
        assert_eq!(passed(Borrow::Collapse(1)), Type::shared(Type::unit()));
    }
}
