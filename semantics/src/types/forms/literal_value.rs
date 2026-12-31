use super::{ExpressionForm, LiteralUnknowns};
use crate::core::Literal;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::literal_kind::LiteralKind;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct LiteralValue<'e> {
    literal: &'e Literal,
    span: Span,
}

impl<'e> LiteralValue<'e> {
    pub(in crate::types) fn new(literal: &'e Literal, span: Span) -> Self {
        Self { literal, span }
    }

    pub(in crate::types) fn literal_type<C: LiteralUnknowns>(&self, context: &mut C) -> Type {
        match LiteralKind::of(self.literal) {
            number @ (LiteralKind::Integer | LiteralKind::Float) => context.fresh_literal(number),
            fixed @ (LiteralKind::Text | LiteralKind::Boolean) => fixed.default_type(),
        }
    }

    pub(in crate::types) fn typed(&self, ty: Type) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Leaf(TypedLeaf::Literal(self.literal.clone())),
            ty,
            span: self.span,
        }
    }
}

impl<C: LiteralUnknowns> ExpressionForm<C> for LiteralValue<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        Ok(self.typed(self.literal_type(context)))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::LiteralValue;
    use crate::core::{Literal, PrimitiveType};
    use crate::reader::{Number, NumberValue};
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{ExpressionForm, LiteralUnknowns};
    use crate::types::literal_kind::LiteralKind;
    use crate::types::ty::Type;

    #[derive(Default)]
    struct LiteralFixture {
        kinds: Vec<LiteralKind>,
    }

    impl LiteralFixture {
        fn type_of(&mut self, literal: Literal) -> Option<Type> {
            LiteralValue::new(&literal, FormFixtures::span())
                .type_against(self, None)
                .ok()
                .map(|typed| typed.ty)
        }

        fn number(value: NumberValue) -> Literal {
            Literal::Number(Number::new("1", value))
        }
    }

    impl LiteralUnknowns for LiteralFixture {
        fn fresh_literal(&mut self, kind: LiteralKind) -> Type {
            self.kinds.push(kind);
            Type::Primitive(PrimitiveType::U8)
        }
    }

    #[test]
    fn a_string_literal_is_a_string_reference() {
        let ty = LiteralFixture::default().type_of(Literal::String(Rc::from("x")));
        assert_eq!(ty, Some(Type::str_ref()));
    }

    #[test]
    fn a_bool_literal_is_a_bool() {
        let ty = LiteralFixture::default().type_of(Literal::Bool(true));
        assert_eq!(ty, Some(Type::bool()));
    }

    #[test]
    fn an_integer_literal_is_a_fresh_integer() {
        let mut fixture = LiteralFixture::default();
        fixture.type_of(LiteralFixture::number(NumberValue::Integer(1)));
        assert!(matches!(fixture.kinds.as_slice(), [LiteralKind::Integer]));
    }

    #[test]
    fn a_float_literal_is_a_fresh_float() {
        let mut fixture = LiteralFixture::default();
        fixture.type_of(LiteralFixture::number(NumberValue::Float(1.5)));
        assert!(matches!(fixture.kinds.as_slice(), [LiteralKind::Float]));
    }
}
