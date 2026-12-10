use super::{
    ChildTyping, ExpressionForm, RecursiveTryWarnings, TryConversions, TrySources, TryTargets,
    TypeDisplays, TypeUnification, UnknownResolution, Unknowns,
};
use crate::core::Expr;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::problems::TypeProblems;
use crate::types::try_source::TrySource;
use crate::types::try_target::TryTarget;
use crate::types::ty::Type;
use crate::types::typed::{TryErrorConversion, TypedExpr, TypedExprKind};

pub(in crate::types) struct Propagation<'e> {
    value: &'e Expr,
    span: Span,
}

impl<'e> Propagation<'e> {
    pub(in crate::types) fn new(value: &'e Expr, span: Span) -> Self {
        Self { value, span }
    }

    fn type_without_source<C>(
        &self,
        context: &mut C,
        value: TypedExpr,
        operand: &Type,
    ) -> Result<TypedExpr, Diagnostic>
    where
        C: RecursiveTryWarnings + Unknowns + TypeDisplays,
    {
        if operand.is_unknown()
            && let Some(reported) = context.report_unknown_recursive_try(&value, self.span)
        {
            reported?;
            let unknown = context.fresh();
            return Ok(self.typed(value, TryErrorConversion::Identity, unknown));
        }
        Err(TypeProblems::try_needs_value(
            &context.describe(operand),
            self.span,
        ))
    }

    fn conversion<C>(
        &self,
        context: &mut C,
        source: &TrySource,
        target: &TryTarget,
    ) -> Result<TryErrorConversion, Diagnostic>
    where
        C: Unknowns + TypeUnification + TryConversions,
    {
        let expected = source.returned_with(context.fresh());
        if context.unify(&expected, &target.returns, self.span).is_ok() {
            return Ok(TryErrorConversion::Identity);
        }
        context.convert_try_error(source, &target.returns, self.span)?;
        Ok(TryErrorConversion::Converted)
    }

    fn typed(&self, value: TypedExpr, conversion: TryErrorConversion, ty: Type) -> TypedExpr {
        TypedExpr {
            kind: TypedExprKind::Try {
                value: Box::new(value),
                conversion,
            },
            ty,
            span: self.span,
        }
    }
}

impl<C> ExpressionForm<C> for Propagation<'_>
where
    C: ChildTyping
        + TryTargets
        + UnknownResolution
        + Unknowns
        + TypeUnification
        + TypeDisplays
        + TrySources
        + TryConversions
        + RecursiveTryWarnings,
{
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let target = context.try_target();
        let value = context.type_child(self.value)?;
        let operand = context.resolve(&value.ty);
        let Some(source) = context.try_source(&operand) else {
            return self.type_without_source(context, value, &operand);
        };
        let conversion = self.conversion(context, &source, &target)?;
        Ok(self.typed(value, conversion, source.value))
    }
}

#[cfg(test)]
mod tests {
    use super::Propagation;
    use crate::core::{BindingId, Expr, Literal, PrimitiveType};
    use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
    use crate::source::Span;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        ChildTyping, ExpressionForm, RecursiveTryWarnings, TryConversions, TrySources, TryTargets,
        TypeDisplays, TypeUnification, UnknownResolution, Unknowns,
    };
    use crate::types::try_source::{TrySource, TrySourceKind};
    use crate::types::try_target::TryTarget;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{TryErrorConversion, TypedExpr, TypedExprKind};
    use crate::types::unifier::UnifyError;

    const RESULT: BindingId = BindingId::from_index(1);
    const UNKNOWN_TITLE: &str = "the fixture's unknown recursive try";

    enum RecursiveTry {
        Unrelated,
        Reported,
        FirstReport,
    }

    struct PropagationFixture {
        operand: Type,
        recursive: RecursiveTry,
        unifies: bool,
        conversions: Vec<Type>,
    }

    impl PropagationFixture {
        fn returning(operand: Type) -> Self {
            Self {
                operand,
                recursive: RecursiveTry::Unrelated,
                unifies: true,
                conversions: Vec::new(),
            }
        }

        fn propagate(&mut self) -> Result<TypedExpr, Diagnostic> {
            let value = FormFixtures::leaf(Literal::Bool(true));
            Propagation::new(&value, FormFixtures::span()).type_against(self, None)
        }

        fn value_type() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn result_of_value() -> Type {
            Type::Named(RESULT, vec![Self::value_type(), Type::bool()])
        }

        fn unknown() -> Type {
            Type::Var(TypeVar::new(0))
        }

        fn conversion(typed: &TypedExpr) -> TryErrorConversion {
            let TypedExprKind::Try { conversion, .. } = &typed.kind else {
                panic!("a propagation types a try")
            };
            *conversion
        }

        fn title(result: Result<TypedExpr, Diagnostic>) -> String {
            let Err(diagnostic) = result else {
                panic!("the propagation fails")
            };
            diagnostic.title().to_string()
        }
    }

    impl ChildTyping for PropagationFixture {
        fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
            let typed = FormFixtures::typed_leaf(Literal::Bool(true), self.operand.clone());
            Ok(TypedExpr {
                span: child.span(),
                ..typed
            })
        }
    }

    impl TryTargets for PropagationFixture {
        fn try_target(&self) -> TryTarget {
            TryTarget {
                returns: Type::Named(RESULT, vec![Type::unit(), Type::bool()]),
            }
        }
    }

    impl UnknownResolution for PropagationFixture {
        fn resolve(&self, value: &Type) -> Type {
            value.clone()
        }
    }

    impl Unknowns for PropagationFixture {
        fn fresh(&mut self) -> Type {
            Self::unknown()
        }
    }

    impl TypeUnification for PropagationFixture {
        fn unify(&mut self, _left: &Type, _right: &Type, _span: Span) -> Result<(), UnifyError> {
            if self.unifies {
                Ok(())
            } else {
                Err(UnifyError::Mismatch)
            }
        }
    }

    impl TypeDisplays for PropagationFixture {
        fn describe(&mut self, _ty: &Type) -> String {
            String::from("a number")
        }
    }

    impl TrySources for PropagationFixture {
        fn try_source(&self, operand: &Type) -> Option<TrySource> {
            let Type::Named(binding, arguments) = operand else {
                return None;
            };
            Some(TrySource {
                kind: TrySourceKind::Result,
                binding: *binding,
                value: arguments[0].clone(),
                error: Some(arguments[1].clone()),
            })
        }
    }

    impl TryConversions for PropagationFixture {
        fn convert_try_error(
            &mut self,
            _source: &TrySource,
            returns: &Type,
            _span: Span,
        ) -> Result<(), Diagnostic> {
            self.conversions.push(returns.clone());
            Ok(())
        }
    }

    impl RecursiveTryWarnings for PropagationFixture {
        fn report_unknown_recursive_try(
            &mut self,
            _value: &TypedExpr,
            span: Span,
        ) -> Option<Result<(), Diagnostic>> {
            match self.recursive {
                RecursiveTry::Unrelated => None,
                RecursiveTry::Reported => Some(Ok(())),
                RecursiveTry::FirstReport => Some(Err(Diagnostic::error(
                    DiagnosticCode::TRY_NOT_RESULT_OR_OPTION,
                    UNKNOWN_TITLE,
                    Label::new(span, "here"),
                ))),
            }
        }
    }

    #[test]
    fn a_try_has_the_type_of_the_carried_value() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::result_of_value());
        let typed = fixture.propagate().expect("the result propagates");
        assert_eq!(typed.ty, PropagationFixture::value_type());
    }

    #[test]
    fn a_matching_error_is_not_converted() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::result_of_value());
        let typed = fixture.propagate().expect("the result propagates");
        assert_eq!(
            PropagationFixture::conversion(&typed),
            TryErrorConversion::Identity
        );
    }

    #[test]
    fn a_differing_error_is_converted_into_the_returned_type() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::result_of_value());
        fixture.unifies = false;
        let typed = fixture.propagate().expect("the error converts");
        let returns = fixture.try_target().returns;
        assert_eq!(
            (PropagationFixture::conversion(&typed), fixture.conversions),
            (TryErrorConversion::Converted, vec![returns])
        );
    }

    #[test]
    fn a_value_that_is_no_result_needs_one() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::value_type());
        let title = PropagationFixture::title(fixture.propagate());
        assert_eq!(title, "`try` needs a result or an option");
    }

    #[test]
    fn an_unknown_value_that_no_recursion_explains_needs_a_result() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::unknown());
        let title = PropagationFixture::title(fixture.propagate());
        assert_eq!(title, "`try` needs a result or an option");
    }

    #[test]
    fn a_known_value_is_not_asked_about_recursion() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::value_type());
        fixture.recursive = RecursiveTry::FirstReport;
        let title = PropagationFixture::title(fixture.propagate());
        assert_eq!(title, "`try` needs a result or an option");
    }

    #[test]
    fn the_first_unknown_recursive_try_reports_its_group() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::unknown());
        fixture.recursive = RecursiveTry::FirstReport;
        let title = PropagationFixture::title(fixture.propagate());
        assert_eq!(title, UNKNOWN_TITLE);
    }

    #[test]
    fn a_reported_recursive_try_has_an_unknown_type() {
        let mut fixture = PropagationFixture::returning(PropagationFixture::unknown());
        fixture.recursive = RecursiveTry::Reported;
        let typed = fixture.propagate().expect("the group was reported before");
        assert_eq!(
            (PropagationFixture::conversion(&typed), typed.ty),
            (TryErrorConversion::Identity, PropagationFixture::unknown())
        );
    }
}
