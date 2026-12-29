use super::{Bindings, ExpectedChildTyping, ExpressionForm, ShallowResolution, VariantSites};
use crate::core::{BindingId, Expr, ExprKind, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::fields::FieldOrder;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{TryErrorConversion, TypedExpr, TypedExprKind};
use crate::types::variant_site::VariantSite;

pub(in crate::types) struct VariantConstruction<'e> {
    binding: BindingId,
    arguments: &'e [Expr],
    span: Span,
}

impl<'e> VariantConstruction<'e> {
    pub(in crate::types) fn new(binding: BindingId, arguments: &'e [Expr], span: Span) -> Self {
        Self {
            binding,
            arguments,
            span,
        }
    }

    fn refuse_keyword_on_value_payload<C: Bindings + ShallowResolution>(
        &self,
        context: &C,
        site: &VariantSite,
    ) -> Result<(), Diagnostic> {
        match self.keyword_on_value_payload(context, site) {
            Some(label) => Err(TypeProblems::label_on_positional_payload(
                &context.owner_name(self.binding),
                label,
                site.info.arity,
            )),
            None => Ok(()),
        }
    }

    fn keyword_on_value_payload<C: ShallowResolution>(
        &self,
        context: &C,
        site: &VariantSite,
    ) -> Option<&'e FieldLabel> {
        self.arguments
            .iter()
            .zip(&site.payload)
            .find_map(|(argument, payload)| {
                let label = Self::written_field_keyword(argument)?;
                Self::is_known_non_function(&context.shallow(payload)).then_some(label)
            })
    }

    fn written_field_keyword(argument: &Expr) -> Option<&FieldLabel> {
        match argument.kind() {
            ExprKind::Fn(lambda) => lambda.origin.field_keyword(),
            _ => None,
        }
    }

    fn is_known_non_function(payload: &Type) -> bool {
        !matches!(
            payload.referent(),
            Type::Function(..) | Type::Var(_) | Type::Generic(_)
        )
    }

    fn ok_of_try(typed: &[TypedExpr]) -> Option<TypedExpr> {
        let [
            TypedExpr {
                kind:
                    TypedExprKind::Try {
                        value,
                        conversion: TryErrorConversion::Identity,
                    },
                ..
            },
        ] = typed
        else {
            return None;
        };
        Some((**value).clone())
    }
}

impl<C> ExpressionForm<C> for VariantConstruction<'_>
where
    C: Bindings + ExpectedChildTyping + ShallowResolution + VariantSites,
{
    fn type_against(
        &self,
        context: &mut C,
        hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let site = context.variant_site(self.binding, hint.as_ref());
        if self.arguments.len() != site.info.arity {
            return Err(TypeProblems::wrong_argument_count(
                site.info.arity,
                self.arguments.len(),
                self.span,
            ));
        }
        self.refuse_keyword_on_value_payload(context, &site)?;
        let mut typed = Vec::new();
        for (position, (argument, expected)) in self.arguments.iter().zip(&site.payload).enumerate()
        {
            let expectation = Expectation::plain(expected).with_extent(site.written.at(position));
            typed.push(context.type_child_against(argument, expectation)?);
        }
        if context.is_result_ok(site.info)
            && let Some(value) = Self::ok_of_try(&typed)
        {
            return Ok(value);
        }
        Ok(TypedExpr {
            kind: TypedExprKind::Variant(self.binding, typed, FieldOrder::Declared),
            ty: Type::Named(site.info.owner, site.type_arguments),
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::VariantConstruction;
    use crate::core::{
        Binder, BindingId, BindingKind, Block, BodyItem, ClosureKind, Expr, ExprKind, FieldLabel,
        FieldSpelling, Lambda, LambdaOrigin, Leaf, Literal, PrimitiveType, StructExpr, VariantInfo,
        WritingModule,
    };
    use crate::diagnostic::{Diagnostic, DiagnosticCode};
    use crate::types::expectation::Expectation;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        Bindings, ExpectedChildTyping, ExpressionForm, ShallowResolution, VariantSites,
    };
    use crate::types::problems::{OwnerName, TypeProblems};
    use crate::types::ty::{GenericId, Type, TypeVar};
    use crate::types::typed::{TryErrorConversion, TypedExpr, TypedExprKind};
    use crate::types::variant_site::VariantSite;
    use crate::types::written_parameters::WrittenParts;

    struct VariantFixture {
        result_ok: bool,
        child_conversion: Option<TryErrorConversion>,
        site_expected: Option<Option<Type>>,
        payload_expected: Vec<Type>,
        payload: Type,
    }

    impl VariantFixture {
        const OWNER: BindingId = BindingId::from_index(1);
        const VARIANT: BindingId = BindingId::from_index(2);
        const READ_VALUE: BindingId = BindingId::from_index(3);
        const NAME: &str = "shape/circle";
        const FIELD: &str = "radius";

        fn new() -> Self {
            Self {
                result_ok: false,
                child_conversion: None,
                site_expected: None,
                payload_expected: Vec::new(),
                payload: Self::payload(),
            }
        }

        fn construct_keyword(&mut self) -> Result<TypedExpr, Diagnostic> {
            self.construct_reader(Self::field_keyword())
        }

        fn construct_reader(&mut self, reader: Expr) -> Result<TypedExpr, Diagnostic> {
            let arguments = [reader];
            VariantConstruction::new(Self::VARIANT, &arguments, FormFixtures::span())
                .type_against(self, None)
        }

        fn field_keyword() -> Expr {
            Self::reader_of(LambdaOrigin::FieldKeyword(Self::label()))
        }

        fn reader_of(origin: LambdaOrigin) -> Expr {
            let span = FormFixtures::span();
            let value = Expr::new(ExprKind::Leaf(Leaf::Var(Self::READ_VALUE)), span);
            let read = Expr::new(
                ExprKind::Struct(StructExpr::Field(Box::new(value), Self::label())),
                span,
            );
            let parameter = Binder {
                binding: Self::READ_VALUE,
                annotation: None,
                span,
            };
            let body = Block {
                items: vec![BodyItem::Expr(read)],
            };
            let reader = Lambda {
                origin,
                ..Lambda::new(vec![parameter], body)
            };
            Expr::new(ExprKind::Fn(Rc::new(reader)), span)
        }

        fn label() -> FieldLabel {
            FieldLabel {
                name: Self::FIELD.into(),
                span: FormFixtures::span(),
                spelling: FieldSpelling::Keyword,
                written_in: WritingModule::default(),
            }
        }

        fn function_payload() -> Type {
            Type::Function(
                ClosureKind::Fn,
                vec![Self::payload()],
                Box::new(Self::payload()),
            )
        }

        fn keyword_code(&mut self) -> Option<DiagnosticCode> {
            self.construct_keyword()
                .err()
                .and_then(|diagnostic| diagnostic.code().cloned())
        }

        fn construct(&mut self, arguments: usize) -> Result<TypedExpr, Diagnostic> {
            self.construct_with_hint(arguments, None)
        }

        fn construct_with_hint(
            &mut self,
            arguments: usize,
            hint: Option<&Type>,
        ) -> Result<TypedExpr, Diagnostic> {
            let arguments: Vec<Expr> = (0..arguments).map(|_| Self::argument()).collect();
            VariantConstruction::new(Self::VARIANT, &arguments, FormFixtures::span())
                .type_against(self, hint.map(Expectation::plain))
        }

        fn argument() -> Expr {
            FormFixtures::leaf(Literal::Bool(true))
        }

        fn literal() -> TypedExpr {
            FormFixtures::typed_leaf(Literal::Bool(true), Type::bool())
        }

        fn payload() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn type_argument() -> Type {
            Type::Primitive(PrimitiveType::U8)
        }
    }

    impl ExpectedChildTyping for VariantFixture {
        fn type_child_guided_by(
            &mut self,
            _child: &Expr,
            _expectation: &Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            unreachable!("a variant fits each payload")
        }

        fn type_child_against(
            &mut self,
            _child: &Expr,
            expectation: Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            self.payload_expected.push(expectation.expected.clone());
            let typed = match self.child_conversion {
                Some(conversion) => TypedExpr {
                    kind: TypedExprKind::Try {
                        value: Box::new(Self::literal()),
                        conversion,
                    },
                    ..Self::literal()
                },
                None => Self::literal(),
            };
            Ok(typed)
        }
    }

    impl Bindings for VariantFixture {
        fn binding_name(&self, _binding: BindingId) -> String {
            Self::NAME.to_string()
        }

        fn shown_name(&self, binding: BindingId) -> String {
            self.binding_name(binding)
        }

        fn owner_name(&self, binding: BindingId) -> OwnerName {
            OwnerName::unqualified(&self.binding_name(binding))
        }

        fn binding_kind(&self, _binding: BindingId) -> BindingKind {
            BindingKind::Local
        }
    }

    impl ShallowResolution for VariantFixture {
        fn shallow(&self, value: &Type) -> Type {
            value.clone()
        }
    }

    impl VariantSites for VariantFixture {
        fn variant_site(&mut self, _binding: BindingId, hint: Option<&Expectation>) -> VariantSite {
            self.site_expected = Some(hint.map(|hint| hint.expected.clone()));
            VariantSite {
                info: VariantInfo {
                    owner: Self::OWNER,
                    index: 0,
                    arity: 1,
                },
                type_arguments: vec![Self::type_argument()],
                payload: vec![self.payload.clone()],
                written: WrittenParts::with_fresh_arguments(&[]),
            }
        }

        fn is_result_ok(&self, _info: VariantInfo) -> bool {
            self.result_ok
        }

        fn field_labels(
            &self,
            _info: VariantInfo,
            _given: &[(FieldLabel, Expr)],
        ) -> Option<Vec<Rc<str>>> {
            None
        }
    }

    #[test]
    fn a_wrong_number_of_arguments_is_refused() {
        assert!(VariantFixture::new().construct(2).is_err());
    }

    #[test]
    fn each_argument_is_typed_against_its_payload_type() {
        let mut fixture = VariantFixture::new();
        let _ = fixture.construct(1);
        assert_eq!(fixture.payload_expected, [VariantFixture::payload()]);
    }

    #[test]
    fn the_hint_chooses_the_site() {
        let mut fixture = VariantFixture::new();
        let hint = VariantFixture::type_argument();
        let _ = fixture.construct_with_hint(1, Some(&hint));
        assert_eq!(fixture.site_expected, Some(Some(hint)));
    }

    #[test]
    fn a_variant_has_its_owner_and_type_arguments() {
        let typed = VariantFixture::new()
            .construct(1)
            .map(|typed| typed.ty)
            .ok();
        let owner = Type::Named(VariantFixture::OWNER, vec![VariantFixture::type_argument()]);
        assert_eq!(typed, Some(owner));
    }

    #[test]
    fn an_ok_of_an_unconverted_try_is_the_tried_value() {
        let mut fixture = VariantFixture::new();
        fixture.result_ok = true;
        fixture.child_conversion = Some(TryErrorConversion::Identity);
        let typed = fixture.construct(1).map(|typed| typed.ty).ok();
        assert_eq!(typed, Some(Type::bool()));
    }

    #[test]
    fn an_ok_of_a_converted_try_stays_a_variant() {
        let mut fixture = VariantFixture::new();
        fixture.result_ok = true;
        fixture.child_conversion = Some(TryErrorConversion::Converted);
        let typed = fixture.construct(1).map(|typed| typed.kind).ok();
        assert!(matches!(typed, Some(TypedExprKind::Variant(..))));
    }

    #[test]
    fn a_try_in_another_variant_stays_a_variant() {
        let mut fixture = VariantFixture::new();
        fixture.child_conversion = Some(TryErrorConversion::Identity);
        let typed = fixture.construct(1).map(|typed| typed.kind).ok();
        assert!(matches!(typed, Some(TypedExprKind::Variant(..))));
    }

    #[test]
    fn a_keyword_on_a_value_payload_gets_the_by_position_help() {
        let refusal = TypeProblems::label_on_positional_payload(
            &OwnerName::unqualified(VariantFixture::NAME),
            &VariantFixture::label(),
            1,
        );
        let reported = VariantFixture::new()
            .construct_keyword()
            .err()
            .map(|diagnostic| format!("{diagnostic:?}"));
        assert_eq!(reported, Some(format!("{refusal:?}")));
    }

    #[test]
    fn a_keyword_on_a_borrowed_function_payload_stays_a_value() {
        let mut fixture = VariantFixture::new();
        fixture.payload = Type::shared(VariantFixture::function_payload());
        assert_eq!(fixture.keyword_code(), None);
    }

    #[test]
    fn a_keyword_on_a_function_payload_stays_a_value() {
        let mut fixture = VariantFixture::new();
        fixture.payload = VariantFixture::function_payload();
        assert_eq!(fixture.keyword_code(), None);
    }

    #[test]
    fn a_keyword_on_a_generic_payload_stays_a_value() {
        let mut fixture = VariantFixture::new();
        fixture.payload = Type::Generic(GenericId::new(0));
        assert_eq!(fixture.keyword_code(), None);
    }

    #[test]
    fn a_keyword_on_an_open_payload_stays_a_value() {
        let mut fixture = VariantFixture::new();
        fixture.payload = Type::Var(TypeVar::new(0));
        assert_eq!(fixture.keyword_code(), None);
    }

    #[test]
    fn a_written_reader_on_a_value_payload_is_typed_as_a_value() {
        let reader = VariantFixture::reader_of(LambdaOrigin::Written);
        let mut fixture = VariantFixture::new();
        assert!(fixture.construct_reader(reader).is_ok());
    }
}
