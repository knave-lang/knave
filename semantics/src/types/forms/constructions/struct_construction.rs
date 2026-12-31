use super::struct_fields::StructFields;
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::body::Expectation;
use crate::types::forms::{ExpressionForm, StructConstructionTyping};
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

pub(in crate::types) struct StructConstruction<'e> {
    binding: BindingId,
    fields: &'e [(FieldLabel, Expr)],
    span: Span,
}

impl<'e> StructConstruction<'e> {
    pub(in crate::types) fn new(
        binding: BindingId,
        fields: &'e [(FieldLabel, Expr)],
        span: Span,
    ) -> Self {
        Self {
            binding,
            fields,
            span,
        }
    }
}

impl<C: StructConstructionTyping> ExpressionForm<C> for StructConstruction<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let arguments = context.fresh_arguments(self.binding);
        let fields = StructFields::constructed(context, self.binding, &arguments);
        let typed_fields = fields.type_values(context, self.fields)?;
        fields.require_every_field(context, self.fields, self.span)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Struct(TypedStructExpr::New(self.binding, typed_fields)),
            ty: Type::Named(self.binding, arguments),
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::diagnostic::SimilarName;
    use crate::types::forms::constructions::StructFixture;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExprKind, TypedStructExpr};

    #[test]
    fn a_new_struct_has_its_type_with_fresh_arguments() {
        let ty = StructFixture::new()
            .construct(&["x", "y"])
            .map(|typed| typed.ty);
        assert_eq!(ty.ok(), Some(StructFixture::point()));
    }

    #[test]
    fn a_new_struct_keeps_its_fields_in_written_order() {
        let constructed = StructFixture::new().construct(&["y", "x"]);
        let names: Vec<Rc<str>> = match constructed.map(|typed| typed.kind) {
            Ok(TypedExprKind::Struct(TypedStructExpr::New(StructFixture::POINT, fields))) => {
                fields.into_iter().map(|(label, _)| label.name).collect()
            }
            _ => Vec::new(),
        };
        assert_eq!(names, [Rc::from("y"), Rc::from("x")]);
    }

    #[test]
    fn each_field_value_is_typed_against_its_declared_type() {
        let mut fixture = StructFixture::new();
        let _ = fixture.construct(&["y", "x"]);
        assert_eq!(fixture.expected, [Type::unit(), StructFixture::argument()]);
    }

    #[test]
    fn a_repeated_field_is_refused() {
        let refusal = StructFixture::refusal(StructFixture::new().construct(&["x", "x"]));
        let label = StructFixture::label("x", 1);
        let expected =
            TypeProblems::repeated_field(StructFixture::NAME, &label, FormFixtures::span_at(0));
        assert_eq!(refusal, Some(format!("{expected:?}")));
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let refusal = StructFixture::refusal(StructFixture::new().construct(&["x", "z"]));
        let label = StructFixture::label("z", 1);
        let similar = SimilarName::closest("z", &[Rc::from("x"), Rc::from("y")]);
        let expected = TypeProblems::unknown_field(StructFixture::NAME, &label, similar);
        assert_eq!(refusal, Some(format!("{expected:?}")));
    }

    #[test]
    fn a_missing_field_is_refused() {
        let refusal = StructFixture::refusal(StructFixture::new().construct(&["x"]));
        let expected = TypeProblems::missing_fields(
            StructFixture::NAME,
            &[Rc::from("y")],
            FormFixtures::span(),
        );
        assert_eq!(refusal, Some(format!("{expected:?}")));
    }
}
