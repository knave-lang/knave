use super::{
    ArgumentTyping, BoxCoercion, CalleeFunctions, ChangeNotes, ChildTyping, ExpressionForm,
    FunctionCopying, TypeCoercions, TypeFitting, UnknownResolution,
};
use crate::core::{BindingId, Expr};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::expected_call::ExpectedCall;
use crate::types::function_shape::FunctionShape;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;
use crate::types::typed::{CallArguments, TypedExpr, TypedExprKind};

pub(in crate::types) struct Application<'e> {
    callee: &'e Expr,
    arguments: &'e [Expr],
    span: Span,
}

impl<'e> Application<'e> {
    pub(in crate::types) fn new(callee: &'e Expr, arguments: &'e [Expr], span: Span) -> Self {
        Self {
            callee,
            arguments,
            span,
        }
    }

    fn function_shape<C: CalleeFunctions>(
        &self,
        context: &mut C,
        callee: &TypedExpr,
    ) -> Result<FunctionShape, Diagnostic> {
        let shape = context.expect_function(callee, self.arguments.len())?;
        if shape.parameters.len() != self.arguments.len() {
            return Err(TypeProblems::wrong_argument_count(
                shape.parameters.len(),
                self.arguments.len(),
                self.span,
            ));
        }
        Ok(shape)
    }

    fn expect_result<C>(
        &self,
        context: &mut C,
        expected: Option<&Type>,
        result: &Type,
    ) -> Result<(), Diagnostic>
    where
        C: UnknownResolution + TypeCoercions + TypeFitting,
    {
        let Some(expected) = expected else {
            return Ok(());
        };
        let resolved = context.resolve(result);
        let expected_resolved = context.resolve(expected);
        if resolved.has_vars()
            && (resolved.shares_head_with(&expected_resolved)
                || context.coerces(&expected_resolved, &resolved, self.span))
        {
            context.fit(Expectation::plain(expected), result, self.span)?;
        }
        Ok(())
    }
}

impl<C> ExpressionForm<C> for Application<'_>
where
    C: ChildTyping
        + FunctionCopying
        + CalleeFunctions
        + ChangeNotes
        + ArgumentTyping
        + UnknownResolution
        + TypeCoercions
        + TypeFitting
        + BoxCoercion,
{
    fn type_against(
        &self,
        context: &mut C,
        hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let expected = hint.map(|hint| hint.expected);
        let callee = context.type_child(self.callee)?;
        let callee = context.copy_bound_function(callee);
        let FunctionShape { parameters, result } = self.function_shape(context, &callee)?;
        let coercion = BoxObjectCoercion::between(context, expected, &result);
        if coercion.is_none() {
            self.expect_result(context, expected, &result)?;
        }
        let expected_call = ExpectedCall::of_result(&parameters, expected);
        let typed_arguments =
            context.type_arguments(Some(&callee), &expected_call, self.arguments)?;
        context.note_call(&callee);
        let typed_arguments =
            CallArguments::of_written_call(typed_arguments, self.callee.passing_expansion());
        let call = TypedExpr {
            kind: TypedExprKind::Call(Box::new(callee), typed_arguments),
            ty: result,
            span: self.span,
        };
        Ok(match coercion {
            Some(coercion) => coercion.coerce(context, call),
            None => call,
        })
    }
}

struct BoxObjectCoercion<'t> {
    trait_binding: BindingId,
    expected: &'t Type,
}

impl<'t> BoxObjectCoercion<'t> {
    fn between(
        context: &impl UnknownResolution,
        expected: Option<&'t Type>,
        result: &Type,
    ) -> Option<Self> {
        let expected = expected?;
        let Type::Named(expected_box, expected_arguments) = context.resolve(expected) else {
            return None;
        };
        let [Type::TraitObject(trait_binding)] = expected_arguments.as_slice() else {
            return None;
        };
        let Type::Named(result_box, result_arguments) = context.resolve(result) else {
            return None;
        };
        if result_box != expected_box || result_arguments.len() != 1 {
            return None;
        }
        Some(Self {
            trait_binding: *trait_binding,
            expected,
        })
    }

    fn coerce(
        &self,
        context: &mut (impl UnknownResolution + BoxCoercion),
        call: TypedExpr,
    ) -> TypedExpr {
        let Type::Named(_, arguments) = context.resolve(&call.ty) else {
            unreachable!("a boxed call has a box type")
        };
        let boxed = arguments
            .first()
            .expect("a boxed call has one type argument");
        if matches!(boxed, Type::TraitObject(object) if *object == self.trait_binding) {
            return TypedExpr {
                ty: self.expected.clone(),
                ..call
            };
        }
        context.require_boxed_trait(self.trait_binding, boxed, call.span);
        let span = call.span;
        TypedExpr {
            kind: TypedExprKind::TraitObject(Box::new(call), self.trait_binding),
            ty: self.expected.clone(),
            span,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Application;
    use crate::core::{BindingId, Expr, Literal};
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::expectation::Expectation;
    use crate::types::expected_call::ExpectedCall;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        ArgumentTyping, BoxCoercion, CalleeFunctions, ChangeNotes, ChildTyping, ExpressionForm,
        FunctionCopying, TypeCoercions, TypeFitting, UnknownResolution,
    };
    use crate::types::function_shape::FunctionShape;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind};

    struct ApplicationFixture {
        parameters: usize,
        result: Type,
        coerces: bool,
        fits: Vec<Type>,
        boxed_traits: Vec<(BindingId, Type)>,
        unknown: Option<Type>,
        noted_calls: usize,
    }

    impl ApplicationFixture {
        const BOX: BindingId = BindingId::from_index(0);
        const OTHER_BOX: BindingId = BindingId::from_index(1);
        const SHAPE: BindingId = BindingId::from_index(2);
        const CIRCLE: BindingId = BindingId::from_index(3);

        fn returning(result: Type) -> Self {
            Self {
                parameters: 1,
                result,
                coerces: false,
                fits: Vec::new(),
                boxed_traits: Vec::new(),
                unknown: None,
                noted_calls: 0,
            }
        }

        fn call(
            &mut self,
            arguments: usize,
            expected: Option<&Type>,
        ) -> Result<TypedExpr, Diagnostic> {
            let callee = FormFixtures::leaf(Literal::Bool(true));
            let arguments: Vec<Expr> = (0..arguments)
                .map(|_| FormFixtures::leaf(Literal::Bool(true)))
                .collect();
            Application::new(&callee, &arguments, FormFixtures::span())
                .type_against(self, expected.map(Expectation::plain))
        }

        fn call_expecting(&mut self, expected: &Type) -> TypedExpr {
            self.call(1, Some(expected)).expect("the call types")
        }

        fn boxed(content: Type) -> Type {
            Type::Named(Self::BOX, vec![content])
        }

        fn boxed_shape() -> Type {
            Self::boxed(Type::TraitObject(Self::SHAPE))
        }

        fn circle() -> Type {
            Type::Named(Self::CIRCLE, Vec::new())
        }

        fn unknown() -> Type {
            Type::Var(TypeVar::new(0))
        }
    }

    impl FunctionCopying for ApplicationFixture {
        fn copy_bound_function(&self, value: TypedExpr) -> TypedExpr {
            value
        }

        fn binds_function(&self, _value: &TypedExpr) -> bool {
            false
        }
    }

    impl ChildTyping for ApplicationFixture {
        fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
            Ok(TypedExpr {
                span: child.span(),
                ..FormFixtures::typed_leaf(Literal::Bool(true), Type::bool())
            })
        }
    }

    impl CalleeFunctions for ApplicationFixture {
        fn expect_function(
            &mut self,
            _callee: &TypedExpr,
            _argument_count: usize,
        ) -> Result<FunctionShape, Diagnostic> {
            Ok(FunctionShape {
                parameters: vec![Type::bool(); self.parameters],
                result: self.result.clone(),
            })
        }
    }

    impl ChangeNotes for ApplicationFixture {
        fn note_mutable_borrow(&mut self) {
            unreachable!("the fixture borrows nothing")
        }

        fn note_call(&mut self, _callee: &TypedExpr) {
            self.noted_calls += 1;
        }
    }

    impl ArgumentTyping for ApplicationFixture {
        fn type_arguments(
            &mut self,
            _callee: Option<&TypedExpr>,
            _expected: &ExpectedCall<'_>,
            arguments: &[Expr],
        ) -> Result<Vec<TypedArgument>, Diagnostic> {
            Ok(arguments
                .iter()
                .map(|argument| TypedArgument {
                    value: self.type_child(argument).expect("a leaf types"),
                    borrow: Borrow::Shared,
                })
                .collect())
        }

        fn pass_first_argument(
            &mut self,
            _callee: &TypedExpr,
            _parameters: &[Type],
            _value: &TypedExpr,
        ) -> Result<Borrow, Diagnostic> {
            unreachable!("a call passes every argument through `type_arguments`")
        }
    }

    impl UnknownResolution for ApplicationFixture {
        fn resolve(&self, value: &Type) -> Type {
            match (value, &self.unknown) {
                (Type::Var(_), Some(found)) => found.clone(),
                _ => value.clone(),
            }
        }
    }

    impl TypeCoercions for ApplicationFixture {
        fn coerces(&mut self, _expected: &Type, _found: &Type, _span: Span) -> bool {
            self.coerces
        }
    }

    impl TypeFitting for ApplicationFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            _found: &Type,
            _span: Span,
        ) -> Result<(), Diagnostic> {
            self.fits.push(expectation.expected.clone());
            Ok(())
        }
    }

    impl BoxCoercion for ApplicationFixture {
        fn require_boxed_trait(&mut self, trait_binding: BindingId, boxed: &Type, _span: Span) {
            self.boxed_traits.push((trait_binding, boxed.clone()));
        }
    }

    #[test]
    fn a_call_is_noted_once() {
        let mut fixture = ApplicationFixture::returning(Type::unit());
        fixture.call(1, None).expect("the call types");
        assert_eq!(fixture.noted_calls, 1);
    }

    #[test]
    fn a_call_with_the_wrong_argument_count_is_refused() {
        let mut fixture = ApplicationFixture::returning(Type::unit());
        assert!(fixture.call(2, None).is_err());
    }

    #[test]
    fn a_call_has_its_callee_result_type() {
        let mut fixture = ApplicationFixture::returning(Type::unit());
        let call = fixture.call(1, None).expect("the call types");
        assert_eq!(call.ty, Type::unit());
        assert!(matches!(call.kind, TypedExprKind::Call(_, arguments) if arguments.len() == 1));
    }

    #[test]
    fn a_result_with_unknowns_is_fitted_to_an_expectation_of_its_head() {
        let mut fixture =
            ApplicationFixture::returning(ApplicationFixture::boxed(ApplicationFixture::unknown()));
        let expected = ApplicationFixture::boxed(Type::bool());
        fixture.call_expecting(&expected);
        assert_eq!(fixture.fits, vec![expected]);
    }

    #[test]
    fn a_result_with_unknowns_is_fitted_to_an_expectation_it_coerces_to() {
        let mut fixture = ApplicationFixture::returning(ApplicationFixture::unknown());
        fixture.coerces = true;
        fixture.call_expecting(&Type::bool());
        assert_eq!(fixture.fits, vec![Type::bool()]);
    }

    #[test]
    fn a_result_with_unknowns_is_left_to_the_caller_when_it_neither_shares_nor_coerces() {
        let mut fixture =
            ApplicationFixture::returning(ApplicationFixture::boxed(ApplicationFixture::unknown()));
        fixture.call_expecting(&Type::bool());
        assert!(fixture.fits.is_empty());
    }

    #[test]
    fn a_known_result_is_left_to_the_caller() {
        let mut fixture = ApplicationFixture::returning(Type::bool());
        fixture.call_expecting(&Type::bool());
        assert!(fixture.fits.is_empty());
    }

    #[test]
    fn a_boxed_value_becomes_the_expected_trait_object() {
        let mut fixture =
            ApplicationFixture::returning(ApplicationFixture::boxed(ApplicationFixture::circle()));
        let expected = ApplicationFixture::boxed_shape();
        let call = fixture.call_expecting(&expected);
        assert_eq!(call.ty, expected);
        assert!(matches!(
            call.kind,
            TypedExprKind::TraitObject(_, ApplicationFixture::SHAPE)
        ));
        assert_eq!(
            fixture.boxed_traits,
            vec![(ApplicationFixture::SHAPE, ApplicationFixture::circle())]
        );
        assert!(fixture.fits.is_empty());
    }

    #[test]
    fn a_boxed_trait_object_of_the_expected_trait_stays_as_it_is() {
        let mut fixture = ApplicationFixture::returning(ApplicationFixture::boxed_shape());
        let call = fixture.call_expecting(&ApplicationFixture::boxed_shape());
        assert!(matches!(call.kind, TypedExprKind::Call(..)));
        assert!(fixture.boxed_traits.is_empty());
    }

    #[test]
    fn a_boxed_trait_object_of_another_trait_is_coerced() {
        let other = ApplicationFixture::boxed(Type::TraitObject(ApplicationFixture::CIRCLE));
        let mut fixture = ApplicationFixture::returning(other);
        let call = fixture.call_expecting(&ApplicationFixture::boxed_shape());
        assert!(matches!(call.kind, TypedExprKind::TraitObject(..)));
    }

    #[test]
    fn a_value_in_another_box_is_not_coerced() {
        let other = Type::Named(
            ApplicationFixture::OTHER_BOX,
            vec![ApplicationFixture::circle()],
        );
        let mut fixture = ApplicationFixture::returning(other);
        let call = fixture.call_expecting(&ApplicationFixture::boxed_shape());
        assert!(matches!(call.kind, TypedExprKind::Call(..)));
    }

    #[test]
    fn a_box_without_one_type_argument_is_not_coerced() {
        let empty = Type::Named(ApplicationFixture::BOX, Vec::new());
        let mut fixture = ApplicationFixture::returning(empty);
        let call = fixture.call_expecting(&ApplicationFixture::boxed_shape());
        assert!(matches!(call.kind, TypedExprKind::Call(..)));
    }

    #[test]
    fn a_call_whose_unknown_result_is_the_expected_box_takes_the_expected_type() {
        let mut fixture = ApplicationFixture {
            unknown: Some(ApplicationFixture::boxed_shape()),
            ..ApplicationFixture::returning(ApplicationFixture::unknown())
        };
        let typed = fixture.call_expecting(&ApplicationFixture::boxed_shape());
        assert_eq!(typed.ty, ApplicationFixture::boxed_shape());
    }
}
