use std::rc::Rc;

use super::{Bindings, ExpectedChildTyping, ExpressionForm, VariantSites};
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::field_order::FieldOrder;
use crate::types::labeled_fields::LabeledFields;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};
use crate::types::variant_site::VariantSite;

pub(in crate::types) struct LabeledVariantConstruction<'e> {
    binding: BindingId,
    fields: &'e [(FieldLabel, Expr)],
    span: Span,
}

impl<'e> LabeledVariantConstruction<'e> {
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

    fn declared_fields<C: VariantSites>(
        &self,
        context: &C,
        variant_name: &str,
        site: &VariantSite,
    ) -> Result<Vec<(Rc<str>, Type)>, Diagnostic> {
        let labels = context
            .field_labels(site.info, self.fields)
            .ok_or_else(|| {
                TypeProblems::label_on_positional_payload(
                    variant_name,
                    &self.fields[0].0,
                    site.info.arity,
                )
            })?;
        Ok(labels
            .into_iter()
            .zip(site.payload.iter().cloned())
            .collect())
    }

    fn type_fields<C: ExpectedChildTyping>(
        &self,
        context: &mut C,
        labeled: &LabeledFields,
    ) -> Result<(Vec<TypedExpr>, FieldOrder), Diagnostic> {
        let mut typed = Vec::new();
        let mut order = Vec::new();
        for (written_position, (_, value)) in self.fields.iter().enumerate() {
            let (position, field_type) = labeled.declared_field(written_position)?;
            typed.push(context.type_child_against(value, Expectation::plain(field_type))?);
            order.push(position);
        }
        Ok((typed, FieldOrder::of(order)))
    }
}

impl<C> ExpressionForm<C> for LabeledVariantConstruction<'_>
where
    C: Bindings + ExpectedChildTyping + VariantSites,
{
    fn type_against(
        &self,
        context: &mut C,
        hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let expected = hint.map(|hint| hint.expected);
        let variant_name = context.binding_name(self.binding);
        let site = context.variant_site(self.binding, expected);
        let declared = self.declared_fields(context, &variant_name, &site)?;
        let labeled = LabeledFields::new(&variant_name, &declared, self.fields);
        let (typed, order) = self.type_fields(context, &labeled)?;
        labeled.require_every_field(self.span)?;
        Ok(TypedExpr {
            kind: TypedExprKind::Variant(self.binding, typed, order),
            ty: Type::Named(site.info.owner, site.type_arguments),
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::LabeledVariantConstruction;
    use crate::core::{
        BindingId, BindingKind, Expr, FieldLabel, FieldSpelling, Literal, PrimitiveType,
        VariantInfo,
    };
    use crate::diagnostic::Diagnostic;
    use crate::types::expectation::Expectation;
    use crate::types::field_order::FieldOrder;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{Bindings, ExpectedChildTyping, ExpressionForm, VariantSites};
    use crate::types::problems::TypeProblems;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExpr, TypedExprKind};
    use crate::types::variant_site::VariantSite;

    struct LabeledVariantFixture {
        labels: Option<Vec<Rc<str>>>,
        site_expected: Option<Option<Type>>,
        field_expected: Vec<Type>,
    }

    impl LabeledVariantFixture {
        const OWNER: BindingId = BindingId::from_index(1);
        const VARIANT: BindingId = BindingId::from_index(2);
        const FIRST: &str = "first";
        const SECOND: &str = "second";
        const NAME: &str = "Shape";
        const ARITY: usize = 2;

        fn new() -> Self {
            Self {
                labels: Some(vec![Self::FIRST.into(), Self::SECOND.into()]),
                site_expected: None,
                field_expected: Vec::new(),
            }
        }

        fn construct(&mut self, labels: &[&str]) -> Result<TypedExpr, Diagnostic> {
            self.construct_with_hint(labels, None)
        }

        fn construct_with_hint(
            &mut self,
            labels: &[&str],
            hint: Option<&Type>,
        ) -> Result<TypedExpr, Diagnostic> {
            let fields: Vec<(FieldLabel, Expr)> =
                labels.iter().map(|label| Self::field(label)).collect();
            LabeledVariantConstruction::new(Self::VARIANT, &fields, FormFixtures::span())
                .type_against(self, hint.map(Expectation::plain))
        }

        fn field(label: &str) -> (FieldLabel, Expr) {
            let label = FieldLabel {
                name: label.into(),
                span: FormFixtures::span(),
                spelling: FieldSpelling::Bare,
            };
            (label, FormFixtures::leaf(Literal::Bool(true)))
        }

        fn first_type() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn second_type() -> Type {
            Type::Primitive(PrimitiveType::F64)
        }

        fn type_argument() -> Type {
            Type::Primitive(PrimitiveType::U8)
        }

        fn field_order(typed: TypedExpr) -> Option<FieldOrder> {
            match typed.kind {
                TypedExprKind::Variant(_, _, order) => Some(order),
                _ => None,
            }
        }
    }

    impl Bindings for LabeledVariantFixture {
        fn binding_name(&self, _binding: BindingId) -> String {
            Self::NAME.to_string()
        }

        fn binding_kind(&self, _binding: BindingId) -> BindingKind {
            BindingKind::Local
        }
    }

    impl ExpectedChildTyping for LabeledVariantFixture {
        fn type_child_against(
            &mut self,
            _child: &Expr,
            expectation: Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            self.field_expected.push(expectation.expected.clone());
            Ok(FormFixtures::typed_leaf(
                Literal::Bool(true),
                expectation.expected.clone(),
            ))
        }
    }

    impl VariantSites for LabeledVariantFixture {
        fn variant_site(&mut self, _binding: BindingId, expected: Option<&Type>) -> VariantSite {
            self.site_expected = Some(expected.cloned());
            VariantSite {
                info: VariantInfo {
                    owner: Self::OWNER,
                    index: 0,
                    arity: Self::ARITY,
                },
                type_arguments: vec![Self::type_argument()],
                payload: vec![Self::first_type(), Self::second_type()],
            }
        }

        fn is_result_ok(&self, _info: VariantInfo) -> bool {
            false
        }

        fn field_labels(
            &self,
            _info: VariantInfo,
            _given: &[(FieldLabel, Expr)],
        ) -> Option<Vec<Rc<str>>> {
            self.labels.clone()
        }
    }

    #[test]
    fn a_label_on_a_positional_payload_is_refused() {
        let mut fixture = LabeledVariantFixture::new();
        fixture.labels = None;
        let code = fixture
            .construct(&[LabeledVariantFixture::FIRST])
            .err()
            .and_then(|diagnostic| diagnostic.code().cloned());
        let (label, _) = LabeledVariantFixture::field(LabeledVariantFixture::FIRST);
        let refusal = TypeProblems::label_on_positional_payload(
            LabeledVariantFixture::NAME,
            &label,
            LabeledVariantFixture::ARITY,
        );
        assert_eq!(code.as_ref(), refusal.code());
    }

    #[test]
    fn a_label_on_a_positional_payload_types_no_field() {
        let mut fixture = LabeledVariantFixture::new();
        fixture.labels = None;
        let _ = fixture.construct(&[LabeledVariantFixture::FIRST]);
        assert!(fixture.field_expected.is_empty());
    }

    #[test]
    fn each_field_is_typed_against_its_declared_type() {
        let mut fixture = LabeledVariantFixture::new();
        let _ = fixture.construct(&[LabeledVariantFixture::SECOND, LabeledVariantFixture::FIRST]);
        let declared = [
            LabeledVariantFixture::second_type(),
            LabeledVariantFixture::first_type(),
        ];
        assert_eq!(fixture.field_expected, declared);
    }

    #[test]
    fn fields_in_declared_order_keep_the_declared_order() {
        let order = LabeledVariantFixture::new()
            .construct(&[LabeledVariantFixture::FIRST, LabeledVariantFixture::SECOND])
            .ok()
            .and_then(LabeledVariantFixture::field_order);
        assert!(matches!(order, Some(FieldOrder::Declared)));
    }

    #[test]
    fn fields_out_of_declared_order_record_the_written_order() {
        let order = LabeledVariantFixture::new()
            .construct(&[LabeledVariantFixture::SECOND, LabeledVariantFixture::FIRST])
            .ok()
            .and_then(LabeledVariantFixture::field_order);
        let positions = match order {
            Some(FieldOrder::Written(positions)) => positions.to_vec(),
            _ => Vec::new(),
        };
        assert_eq!(positions, [1, 0]);
    }

    #[test]
    fn a_missing_field_is_refused() {
        let code = LabeledVariantFixture::new()
            .construct(&[LabeledVariantFixture::FIRST])
            .err()
            .and_then(|diagnostic| diagnostic.code().cloned());
        let missing = [Rc::from(LabeledVariantFixture::SECOND)];
        let refusal = TypeProblems::missing_fields(
            LabeledVariantFixture::NAME,
            &missing,
            FormFixtures::span(),
        );
        assert_eq!(code.as_ref(), refusal.code());
    }

    #[test]
    fn the_hint_chooses_the_site() {
        let mut fixture = LabeledVariantFixture::new();
        let hint = LabeledVariantFixture::type_argument();
        let labels = [LabeledVariantFixture::FIRST, LabeledVariantFixture::SECOND];
        let _ = fixture.construct_with_hint(&labels, Some(&hint));
        assert_eq!(fixture.site_expected, Some(Some(hint)));
    }

    #[test]
    fn a_variant_has_its_owner_and_type_arguments() {
        let ty = LabeledVariantFixture::new()
            .construct(&[LabeledVariantFixture::FIRST, LabeledVariantFixture::SECOND])
            .map(|typed| typed.ty)
            .ok();
        let owner = Type::Named(
            LabeledVariantFixture::OWNER,
            vec![LabeledVariantFixture::type_argument()],
        );
        assert_eq!(ty, Some(owner));
    }
}
