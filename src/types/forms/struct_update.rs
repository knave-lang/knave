use super::struct_fields::StructFields;
use super::updated_owner::UpdatedOwner;
use super::{ExpressionForm, StructUpdateTyping};
use crate::core::{Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::problems::{BorrowedStruct, PathProblems};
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
}

impl<C: StructUpdateTyping> ExpressionForm<C> for StructUpdate<'_> {
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let base = context.type_child(self.base)?;
        let base = context.moved_base(base);
        let labels: Vec<_> = self.fields.iter().map(|(label, _)| label).collect();
        let refuse_borrowed =
            |borrowed: &BorrowedStruct| PathProblems::borrowed_update_base(borrowed, base.span);
        let owner = UpdatedOwner::new(&labels, self.span, &refuse_borrowed);
        let (binding, arguments) = owner.resolve(context, &base.ty, base.span)?;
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
    use std::rc::Rc;

    use crate::core::ReferenceKind;
    use crate::types::fields::FieldOwnerProblems;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::struct_fixture::StructFixture;
    use crate::types::problems::TypeProblems;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{TypedExprKind, TypedStructExpr};
    use crate::types::unifier::LiteralKind;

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
    fn an_open_base_whose_field_no_struct_declares_names_the_field() {
        let mut fixture = StructFixture::of(Type::Var(TypeVar::new(0)));
        fixture.candidates = Vec::new();
        let similar = Some(Rc::from(StructFixture::SIMILAR));
        let expected = FieldOwnerProblems::undeclared(&StructFixture::label("x", 0), similar);
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }

    #[test]
    fn a_base_that_is_an_open_literal_has_no_fields() {
        let mut fixture = StructFixture::of(Type::Var(TypeVar::new(0)));
        fixture.literal = Some(LiteralKind::Integer);
        let expected = TypeProblems::no_fields("int", FormFixtures::span());
        assert_eq!(
            StructFixture::refusal(fixture.update(&["x"])),
            Some(format!("{expected:?}"))
        );
    }

    #[test]
    fn a_borrowed_struct_base_is_refused() {
        let point = StructFixture::point;
        for (base, access) in [
            (Type::shared(point()), ReferenceKind::Shared),
            (Type::mutable(point()), ReferenceKind::Mutable),
            (
                Type::mutable(Type::mutable(point())),
                ReferenceKind::Mutable,
            ),
            (Type::shared(Type::mutable(point())), ReferenceKind::Shared),
            (Type::mutable(Type::shared(point())), ReferenceKind::Shared),
        ] {
            assert_eq!(
                StructFixture::refusal(StructFixture::of(base).update(&["x"])),
                Some(StructFixture::borrowed_base(access))
            );
        }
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
