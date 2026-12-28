use crate::types::{Borrow, Type, TypedArgument};

pub struct PassedValue<'a> {
    argument: &'a TypedArgument,
}

impl<'a> PassedValue<'a> {
    pub fn of(argument: &'a TypedArgument) -> Self {
        Self { argument }
    }

    pub fn ty(&self) -> Option<&'a Type> {
        let copied_layers = match self.argument.borrow {
            Borrow::Shared | Borrow::Mutable => return None,
            Borrow::Deref(layers) | Borrow::Collapse(layers) => layers,
            _ => 0,
        };
        Some((0..copied_layers).fold(&self.argument.value.ty, |ty, _| ty.referent()))
    }
}

#[cfg(test)]
mod tests {
    use super::PassedValue;
    use crate::core::Literal;
    use crate::source::{SourceId, Span};
    use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct ValueFixture;

    impl ValueFixture {
        fn passed_type(ty: Type, borrow: Borrow) -> Option<Type> {
            let value = TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
                ty,
                span: Span::new(SourceId::new(0), 0..0),
            };
            PassedValue::of(&TypedArgument { value, borrow })
                .ty()
                .cloned()
        }
    }

    #[test]
    fn a_borrowed_argument_passes_no_value() {
        for borrow in [Borrow::Shared, Borrow::Mutable] {
            assert_eq!(ValueFixture::passed_type(Type::bool(), borrow), None);
        }
    }

    #[test]
    fn a_copied_argument_passes_the_value_behind_its_references() {
        let lent = || Type::shared(Type::shared(Type::bool()));
        for (borrow, passed) in [
            (Borrow::None, lent()),
            (Borrow::Deref(2), Type::bool()),
            (Borrow::Collapse(1), Type::shared(Type::bool())),
        ] {
            assert_eq!(ValueFixture::passed_type(lent(), borrow), Some(passed));
        }
    }
}
