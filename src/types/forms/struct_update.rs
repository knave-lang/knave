use super::struct_fields::StructFields;
use super::{ExpressionForm, StructUpdateTyping};
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::fields::FieldOwnerProblems;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedStructExpr};

pub(in crate::types) struct StructUpdate<'e> {
    base: &'e Expr,
    fields: &'e [(FieldLabel, Expr)],
    span: Span,
}

impl<'e> StructUpdate<'e> {
    pub(in crate::types) fn new(
        base: &'e Expr,
        fields: &'e [(FieldLabel, Expr)],
        span: Span,
    ) -> Self {
        Self { base, fields, span }
    }

    fn owner<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        base: &TypedExpr,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let owner = context.shallow(&base.ty);
        match owner {
            Type::Named(binding, arguments) if context.is_struct(binding) => {
                Ok((binding, arguments))
            }
            Type::Var(_) => self.owner_from_fields(context, &owner),
            Type::Ref(_, inner) | Type::Mut(_, inner) if context.names_struct(&inner) => Err(
                TypeProblems::borrowed_update_base(&context.show(&inner), base.span),
            ),
            other => Err(context.unbound_update(&other, base.span)),
        }
    }

    fn owner_from_fields<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let candidates = context.structs_with_fields(self.fields);
        let [binding] = candidates.as_slice() else {
            return Err(self.no_sole_owner(context, &candidates));
        };
        let arguments = context.fresh_arguments(*binding);
        let expected = Type::Named(*binding, arguments.clone());
        context.fit(Expectation::plain(&expected), owner, self.span)?;
        Ok((*binding, arguments))
    }

    fn no_sole_owner<C: StructUpdateTyping>(
        &self,
        context: &C,
        candidates: &[BindingId],
    ) -> Diagnostic {
        let visibility = context.field_visibility();
        let private = (candidates.is_empty())
            .then(|| visibility.refusal_of_hidden_declarer(&self.labels()))
            .flatten();
        private.unwrap_or_else(|| self.ambiguous())
    }

    fn ambiguous(&self) -> Diagnostic {
        let (first, _) = self
            .fields
            .first()
            .expect("the expander requires a field in an update");
        FieldOwnerProblems::ambiguous(&first.name, first.span)
    }

    fn labels(&self) -> Vec<&FieldLabel> {
        self.fields.iter().map(|(label, _)| label).collect()
    }
}

impl<C: StructUpdateTyping> ExpressionForm<C> for StructUpdate<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let base = context.type_child(self.base)?;
        let base = context.moved_base(base);
        let (binding, arguments) = self.owner(context, &base)?;
        if let Some(private) = context.field_visibility().refusal(binding, &self.labels()) {
            return Err(private);
        }
        let fields = StructFields::declared_by(context, binding, &arguments);
        let typed_fields = fields.type_values(context, self.fields)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Struct(TypedStructExpr::Update(
                binding,
                Box::new(base),
                typed_fields,
            )),
            ty: Type::Named(binding, arguments),
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::types::fields::FieldOwnerProblems;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::struct_fixture::StructFixture;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{TypedExprKind, TypedStructExpr};

    #[test]
    fn an_update_of_a_struct_keeps_its_type_and_moves_its_base() {
        let mut fixture = StructFixture::new();
        let ty = fixture.update(&["x"]).map(|typed| typed.ty).ok();
        assert_eq!((ty, fixture.moved), (Some(StructFixture::point()), 1));
    }

    #[test]
    fn an_update_types_only_its_given_fields() {
        let mut fixture = StructFixture::new();
        let updated = fixture.update(&["y"]).map(|typed| typed.kind);
        assert!(matches!(
            updated,
            Ok(TypedExprKind::Struct(TypedStructExpr::Update(StructFixture::POINT, _, fields)))
                if fields.len() == 1
        ));
        assert_eq!(fixture.expected, [Type::unit()]);
    }

    #[test]
    fn an_update_refuses_an_unknown_field() {
        let refused = StructFixture::new().update(&["z"]);
        assert!(refused.is_err());
    }

    #[test]
    fn an_open_base_takes_the_one_struct_with_its_fields() {
        let mut fixture = StructFixture::of(Type::Var(TypeVar::new(0)));
        let ty = fixture.update(&["x"]).map(|typed| typed.ty).ok();
        assert_eq!(fixture.fitted, [StructFixture::point()]);
        assert_eq!(ty, Some(StructFixture::point()));
    }

    #[test]
    fn an_open_base_with_several_candidates_is_ambiguous() {
        let mut fixture = StructFixture::of(Type::Var(TypeVar::new(0)));
        fixture.candidates = vec![StructFixture::POINT, StructFixture::LINE];
        let expected = FieldOwnerProblems::ambiguous("x", FormFixtures::span());
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }

    #[test]
    fn a_borrowed_struct_base_is_refused() {
        let mut fixture = StructFixture::of(Type::shared(StructFixture::point()));
        let expected =
            TypeProblems::borrowed_update_base(StructFixture::SHOWN, FormFixtures::span());
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }

    #[test]
    fn a_borrowed_base_that_is_no_struct_is_refused_by_its_field_bounds() {
        let mut fixture = StructFixture::of(Type::shared(Type::bool()));
        let expected = TypeProblems::no_fields(StructFixture::SHOWN, FormFixtures::span());
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }

    #[test]
    fn a_named_base_that_is_no_struct_is_refused_by_its_field_bounds() {
        let mut fixture = StructFixture::of(Type::Named(StructFixture::LINE, Vec::new()));
        let expected = TypeProblems::no_fields(StructFixture::SHOWN, FormFixtures::span());
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }
}
