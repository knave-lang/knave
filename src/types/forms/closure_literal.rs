use crate::types::function_shape::FunctionShape;
use crate::types::sources::FormContext;
use std::rc::Rc;

use super::{
    AnnotationLowering, Body, BodyTyping, ClosureArguments, ClosureResultViewing, CopyDemands,
    ExpectedFunction, ExpressionForm, FunctionFrames, LocalScope, Obligations, ShallowResolution,
    TypeFitting, Unknowns,
};
use crate::core::{Binder, Lambda};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::bounds::{BoundOrigin, BoundOrigins};
use crate::types::expectation::Expectation;
use crate::types::function_frame::FunctionFrame;
use crate::types::inferred_span::{InferredSpan, InferredSpanHolder};
use crate::types::problems::MismatchContext;
use crate::types::result_span::ResultSpan;
use crate::types::returned_call::ReturnedCall;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedLambda};
use crate::types::{ClosureFacts, ClosureKind};

pub(in crate::types) struct ClosureLiteral<'e> {
    lambda: &'e Lambda,
    span: Span,
    expected: Option<ExpectedFunction<'e>>,
}

impl<'e> ClosureLiteral<'e> {
    pub(in crate::types) fn new(
        lambda: &'e Lambda,
        span: Span,
        expected: Option<ExpectedFunction<'e>>,
    ) -> Self {
        Self {
            lambda,
            span,
            expected,
        }
    }
}

impl<C> ExpressionForm<C> for ClosureLiteral<'_>
where
    C: BodyTyping
        + TypeFitting
        + FunctionFrames
        + ClosureResultViewing
        + Obligations
        + Unknowns
        + CopyDemands
        + ShallowResolution
        + InferredSpanHolder,
{
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let params = self.bind_parameters(context)?;
        let result = self.expected_result(context);
        let body = self.type_body(context, &params, &result)?;
        Ok(self.closure(params, body, result))
    }
}

impl ClosureLiteral<'_> {
    fn bind_parameters<C>(&self, context: &mut C) -> Result<Vec<TypedBinder>, Diagnostic>
    where
        C: AnnotationLowering
            + LocalScope
            + Obligations
            + Unknowns
            + CopyDemands
            + ShallowResolution,
    {
        let mut params = Vec::new();
        for (position, param) in self.lambda.params.iter().enumerate() {
            let expected = self.expected_parameter(position);
            params.push(ParameterBinding::new(context).bind(param, expected)?);
        }
        Ok(params)
    }

    fn expected_parameter(&self, position: usize) -> Option<ExpectedParameter<'_>> {
        let expected = self.expected.as_ref()?;
        let parameter = expected.parameters.get(position)?;
        Some(if expected.written {
            ExpectedParameter::Written(parameter)
        } else {
            ExpectedParameter::Inferred(parameter)
        })
    }

    fn expected_result<C: Unknowns>(&self, context: &mut C) -> Type {
        match &self.expected {
            Some(expected) => expected.result.clone(),
            None => context.fresh(),
        }
    }

    fn mismatch_context(&self) -> MismatchContext {
        (self.expected.as_ref()).map_or(MismatchContext::Plain, |expected| expected.context.clone())
    }

    fn type_body<C>(
        &self,
        context: &mut C,
        params: &[TypedBinder],
        result: &Type,
    ) -> Result<TypedBlock, Diagnostic>
    where
        C: BodyTyping + TypeFitting + FunctionFrames + ClosureResultViewing + InferredSpanHolder,
    {
        let frame = FunctionFrame::new(
            Self::parameter_types(params),
            result.clone(),
            ReturnedCall::of(self.lambda),
        );
        let inferred = context.within_frame(frame, |context| {
            InferredSpan::around(context, self.span, |context| {
                let tail = Expectation::new(result, self.mismatch_context());
                Body::new(&self.lambda.body).type_with(context, Some(tail))
            })
        });
        let (body, found) = inferred?;
        let result_span = ResultSpan::of_block(&body).unwrap_or(self.span);
        let expectation = Expectation::new(result, self.mismatch_context());
        context.fit(expectation, &found, result_span)?;
        context.view_closure_result(body, result, &found)
    }

    fn closure(&self, params: Vec<TypedBinder>, body: TypedBlock, result: Type) -> TypedExpr {
        let function = Type::Function(
            ClosureKind::Fn,
            Self::parameter_types(&params),
            Box::new(result),
        );
        let lambda = TypedLambda {
            params,
            body,
            wraps: None,
            kind: ClosureKind::Fn,
            facts: ClosureFacts::default(),
        };
        TypedExpr {
            kind: TypedExprKind::Fn(Rc::new(lambda)),
            ty: function,
            span: self.span,
        }
    }

    fn parameter_types(params: &[TypedBinder]) -> Vec<Type> {
        params.iter().map(|param| param.ty.clone()).collect()
    }
}

enum ExpectedParameter<'e> {
    Written(&'e Type),
    Inferred(&'e Type),
}

impl ExpectedParameter<'_> {
    fn ty(&self) -> &Type {
        match self {
            Self::Written(ty) | Self::Inferred(ty) => ty,
        }
    }
}

struct ParameterBinding<'c, C> {
    context: &'c mut C,
}

impl<'c, C> ParameterBinding<'c, C>
where
    C: AnnotationLowering + LocalScope + Obligations + Unknowns + CopyDemands + ShallowResolution,
{
    fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    fn bind(
        &mut self,
        param: &Binder,
        expected: Option<ExpectedParameter>,
    ) -> Result<TypedBinder, Diagnostic> {
        let ty = match (&param.annotation, &expected) {
            (Some(annotation), _) => self.context.lower_annotation(annotation)?,
            (None, Some(expected)) => expected.ty().clone(),
            (None, None) => self.context.fresh(),
        };
        self.context.bind_local(param.binding, ty.clone());
        if let Some(copied_again) = self.context.copied_again_at(param.binding) {
            (self.context).require_copy(
                &ty,
                BoundOrigins::of(BoundOrigin::CopiedAgain(copied_again)),
            );
        }
        let written_by_signature = matches!(
            expected,
            Some(ExpectedParameter::Written(expected))
                if !matches!(self.context.shallow(expected), Type::Var(_))
        );
        let signature = written_by_signature.then_some(&ty);
        Ok(TypedBinder {
            binding: param.binding,
            written_view: TypedBinder::written_view(param.annotation.as_ref(), signature),
            ty,
            span: param.span,
            annotated: param.annotation.is_some() || written_by_signature,
        })
    }
}

impl<C: FormContext> ClosureArguments for C {
    fn type_closure_argument(
        &mut self,
        lambda: &Lambda,
        span: Span,
        parameter: &FunctionShape,
    ) -> Result<TypedExpr, Diagnostic> {
        let expectation = ExpectedFunction {
            parameters: &parameter.parameters,
            result: &parameter.result,
            context: MismatchContext::Plain,
            written: true,
        };
        ClosureLiteral::new(lambda, span, Some(expectation)).type_against(self, None)
    }
}

#[cfg(test)]
mod tests {
    use crate::types::{TypedProgram, TypedSource};
    use std::rc::Rc;

    use super::ClosureLiteral;
    use crate::core::{
        Binder, BindingId, Block, BodyItem, Expr, Lambda, LambdaOrigin, Literal, PrimitiveType,
        TypeExpr, TypeExprKind,
    };
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::ClosureKind;
    use crate::types::bounds::BoundOrigins;
    use crate::types::expectation::Expectation;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        AnnotationLowering, ChildTyping, ClosureResultViewing, CopyDemands, ExpectedChildTyping,
        ExpectedFunction, ExpressionForm, FunctionFrames, LocalScope, Obligations,
        ShallowResolution, TypeFitting, Unknowns,
    };
    use crate::types::function_frame::FunctionFrame;
    use crate::types::inferred_span::{InferredSpan, InferredSpanHolder};
    use crate::types::problems::MismatchContext;
    use crate::types::recur_target::RecurTarget;
    use crate::types::ty::{Type, TypeVar};
    use crate::types::typed::{
        TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda,
    };

    struct Fit {
        expected: Type,
        found: Type,
        span: Span,
        signature: bool,
    }

    #[derive(Default)]
    struct ClosureFixture {
        unknowns: usize,
        copied: Option<BindingId>,
        copies: Vec<Type>,
        bound: Vec<(BindingId, Type)>,
        fits: Vec<Fit>,
        frames: Vec<RecurTarget>,
        tail: Option<(Type, Option<Span>)>,
        views: Vec<(Type, Type)>,
        solved: Option<(Type, Type)>,
        inferring: InferredSpan,
    }

    impl ClosureFixture {
        const FIRST: BindingId = BindingId::from_index(0);
        const SECOND: BindingId = BindingId::from_index(1);
        const CLOSURE_AT: usize = 10;
        const TAIL_AT: usize = 20;

        fn type_closure(
            &mut self,
            params: Vec<Binder>,
            expected: Option<ExpectedFunction>,
        ) -> TypedExpr {
            let lambda = Self::lambda(params);
            ClosureLiteral::new(&lambda, FormFixtures::span_at(Self::CLOSURE_AT), expected)
                .type_against(self, None)
                .unwrap_or_else(|_| panic!("the fixture fits every type"))
        }

        fn lambda(params: Vec<Binder>) -> Lambda {
            let tail = FormFixtures::leaf_at(Literal::String(Rc::from("x")), Self::TAIL_AT);
            Lambda {
                params,
                body: Block {
                    items: vec![BodyItem::Expr(tail)],
                },
                body_size: 1,
                origin: LambdaOrigin::Written,
            }
        }

        fn parameter(binding: BindingId, annotation: Option<PrimitiveType>) -> Binder {
            let annotation = annotation.map(|primitive| {
                TypeExpr::new(TypeExprKind::Primitive(primitive), FormFixtures::span())
            });
            Binder {
                binding,
                annotation,
                span: FormFixtures::span(),
            }
        }

        fn unannotated() -> Vec<Binder> {
            vec![
                Self::parameter(Self::FIRST, None),
                Self::parameter(Self::SECOND, None),
            ]
        }

        fn signature() -> MismatchContext {
            MismatchContext::Signature {
                signature: FormFixtures::span(),
            }
        }

        fn expecting<'a>(
            parameters: &'a [Type],
            result: &'a Type,
            written: bool,
        ) -> ExpectedFunction<'a> {
            ExpectedFunction {
                parameters,
                result,
                context: Self::signature(),
                written,
            }
        }

        fn unknown(index: usize) -> Type {
            Type::Var(TypeVar::new(index))
        }

        fn text() -> Type {
            Type::Primitive(PrimitiveType::Str)
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn lambda_of(typed: &TypedExpr) -> &TypedLambda {
            let TypedExprKind::Fn(lambda) = &typed.kind else {
                panic!("a closure types as a function")
            };
            lambda
        }

        fn parameter_types(typed: &TypedExpr) -> Vec<Type> {
            let params = &Self::lambda_of(typed).params;
            params.iter().map(|param| param.ty.clone()).collect()
        }

        fn binder(typed: &TypedExpr) -> &TypedBinder {
            &Self::lambda_of(typed).params[0]
        }

        fn result_fit(&self) -> &Fit {
            self.fits.last().expect("the closure fits its result")
        }
    }

    impl ChildTyping for ClosureFixture {
        fn type_child(&mut self, _child: &Expr) -> Result<TypedExpr, Diagnostic> {
            panic!("the closure body has only its tail")
        }
    }

    impl ExpectedChildTyping for ClosureFixture {
        fn type_child_guided_by(
            &mut self,
            _child: &Expr,
            _expectation: &Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            unreachable!("a closure fits its tail")
        }

        fn type_child_against(
            &mut self,
            child: &Expr,
            expectation: Expectation,
        ) -> Result<TypedExpr, Diagnostic> {
            self.tail = Some((expectation.expected.clone(), self.inferring.innermost()));
            let mut typed = FormFixtures::typed_leaf(Literal::Bool(true), Self::text());
            typed.span = child.span();
            Ok(typed)
        }
    }

    impl AnnotationLowering for ClosureFixture {
        fn lower_annotation(&mut self, annotation: &TypeExpr) -> Result<Type, Diagnostic> {
            let TypeExprKind::Primitive(primitive) = annotation.kind() else {
                panic!("the fixture lowers primitives only")
            };
            Ok(Type::Primitive(*primitive))
        }
    }

    impl LocalScope for ClosureFixture {
        fn bind_local(&mut self, binding: BindingId, ty: Type) {
            self.bound.push((binding, ty));
        }
    }

    impl TypeFitting for ClosureFixture {
        fn fit(
            &mut self,
            expectation: Expectation,
            found: &Type,
            span: Span,
        ) -> Result<(), Diagnostic> {
            self.fits.push(Fit {
                expected: expectation.expected.clone(),
                found: found.clone(),
                span,
                signature: matches!(expectation.context, MismatchContext::Signature { .. }),
            });
            Ok(())
        }
    }

    impl FunctionFrames for ClosureFixture {
        fn within_frame<T>(
            &mut self,
            frame: FunctionFrame,
            body: impl FnOnce(&mut Self) -> T,
        ) -> T {
            self.frames.push(frame.recur_target().clone());
            body(self)
        }

        fn is_inside_function(&self) -> bool {
            !self.frames.is_empty()
        }
    }

    impl ClosureResultViewing for ClosureFixture {
        fn view_closure_result(
            &mut self,
            mut body: TypedBlock,
            result: &Type,
            found: &Type,
        ) -> Result<TypedBlock, Diagnostic> {
            self.views.push((result.clone(), found.clone()));
            if let Some(TypedBodyItem::Expr(last)) = body.items.last_mut() {
                last.ty = Type::shared(found.clone());
            }
            Ok(body)
        }
    }

    impl Obligations for ClosureFixture {
        fn require_copy(&mut self, value: &Type, _origins: BoundOrigins) {
            self.copies.push(value.clone());
        }
    }

    impl Unknowns for ClosureFixture {
        fn fresh(&mut self) -> Type {
            self.unknowns += 1;
            Self::unknown(self.unknowns)
        }
    }

    impl CopyDemands for ClosureFixture {
        fn copied_again_at(&self, binding: BindingId) -> Option<Span> {
            (self.copied == Some(binding)).then(FormFixtures::span)
        }
    }

    impl ShallowResolution for ClosureFixture {
        fn shallow(&self, value: &Type) -> Type {
            match &self.solved {
                Some((unknown, solution)) if unknown == value => solution.clone(),
                _ => value.clone(),
            }
        }
    }

    impl InferredSpanHolder for ClosureFixture {
        fn inferred_span_mut(&mut self) -> &mut InferredSpan {
            &mut self.inferring
        }
    }

    #[test]
    fn an_unexpected_closure_takes_unknown_parameters_and_result() {
        let mut fixture = ClosureFixture::default();
        let typed = fixture.type_closure(ClosureFixture::unannotated(), None);
        let unknowns = (1..=3).map(ClosureFixture::unknown).collect::<Vec<_>>();
        let expected = Type::Function(
            ClosureKind::Fn,
            unknowns[..2].to_vec(),
            Box::new(unknowns[2].clone()),
        );
        assert_eq!(typed.ty, expected);
    }

    #[test]
    fn each_parameter_takes_the_expected_type_at_its_position() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text(), ClosureFixture::number()];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert_eq!(ClosureFixture::parameter_types(&typed), parameters.to_vec());
    }

    #[test]
    fn a_written_parameter_type_wins_over_the_expected_one() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text()];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        let written = ClosureFixture::parameter(ClosureFixture::FIRST, Some(PrimitiveType::I64));
        let typed = fixture.type_closure(vec![written], Some(expected));
        assert_eq!(
            ClosureFixture::parameter_types(&typed),
            vec![ClosureFixture::number()]
        );
    }

    #[test]
    fn each_parameter_is_bound_as_a_local() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text(), ClosureFixture::number()];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert_eq!(
            fixture.bound,
            vec![
                (ClosureFixture::FIRST, ClosureFixture::text()),
                (ClosureFixture::SECOND, ClosureFixture::number())
            ]
        );
    }

    #[test]
    fn only_a_parameter_that_must_copy_requires_copy() {
        let mut fixture = ClosureFixture {
            copied: Some(ClosureFixture::SECOND),
            ..ClosureFixture::default()
        };
        let parameters = [ClosureFixture::text(), ClosureFixture::number()];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert_eq!(fixture.copies, vec![ClosureFixture::number()]);
    }

    #[test]
    fn a_parameter_written_by_a_known_signature_type_counts_as_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [Type::shared(ClosureFixture::text())];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, true);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        let binder = ClosureFixture::binder(&typed);
        assert_eq!((binder.annotated, binder.written_view), (true, true));
    }

    #[test]
    fn a_parameter_of_an_unwritten_expectation_is_not_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [Type::shared(ClosureFixture::text())];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        let binder = ClosureFixture::binder(&typed);
        assert_eq!((binder.annotated, binder.written_view), (false, false));
    }

    #[test]
    fn a_parameter_of_an_unknown_signature_type_is_not_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::unknown(0)];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, true);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert!(!ClosureFixture::binder(&typed).annotated);
    }

    #[test]
    fn a_parameter_of_a_solved_signature_type_counts_as_annotated() {
        let unknown = ClosureFixture::unknown(0);
        let mut fixture = ClosureFixture {
            solved: Some((unknown.clone(), ClosureFixture::text())),
            ..ClosureFixture::default()
        };
        let parameters = [unknown];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, true);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert!(ClosureFixture::binder(&typed).annotated);
    }

    #[test]
    fn a_written_parameter_counts_as_annotated() {
        let mut fixture = ClosureFixture::default();
        let written = ClosureFixture::parameter(ClosureFixture::FIRST, Some(PrimitiveType::I64));
        let typed = fixture.type_closure(vec![written], None);
        assert!(ClosureFixture::binder(&typed).annotated);
    }

    #[test]
    fn the_body_is_typed_in_a_frame_of_the_parameters_and_result() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text(), ClosureFixture::number()];
        let result = ClosureFixture::number();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        let frame = &fixture.frames[0];
        assert_eq!(
            (frame.parameters.clone(), frame.result.clone()),
            (parameters.to_vec(), result)
        );
    }

    #[test]
    fn the_tail_expects_the_result_inside_the_closure_span() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text()];
        let result = ClosureFixture::number();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        fixture.type_closure(
            vec![ClosureFixture::parameter(ClosureFixture::FIRST, None)],
            Some(expected),
        );
        let closure_span = FormFixtures::span_at(ClosureFixture::CLOSURE_AT);
        assert_eq!(
            fixture.tail,
            Some((ClosureFixture::number(), Some(closure_span)))
        );
    }

    #[test]
    fn the_tail_is_fitted_to_the_result_in_the_expected_context() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text()];
        let result = ClosureFixture::number();
        let expected = ClosureFixture::expecting(&parameters, &result, false);
        fixture.type_closure(
            vec![ClosureFixture::parameter(ClosureFixture::FIRST, None)],
            Some(expected),
        );
        let fit = fixture.result_fit();
        assert_eq!(
            (
                fit.expected.clone(),
                fit.found.clone(),
                fit.span,
                fit.signature
            ),
            (
                ClosureFixture::number(),
                ClosureFixture::text(),
                FormFixtures::span_at(ClosureFixture::TAIL_AT),
                true
            )
        );
    }

    #[test]
    fn an_unexpected_closure_fits_its_result_in_a_plain_context() {
        let mut fixture = ClosureFixture::default();
        fixture.type_closure(ClosureFixture::unannotated(), None);
        assert!(!fixture.result_fit().signature);
    }

    #[test]
    fn the_tail_takes_the_result_view() {
        let mut fixture = ClosureFixture::default();
        let typed = fixture.type_closure(ClosureFixture::unannotated(), None);
        let body = &ClosureFixture::lambda_of(&typed).body;
        let Some(TypedBodyItem::Expr(tail)) = body.items.last() else {
            panic!("the body keeps its tail")
        };
        assert_eq!(
            (fixture.views, tail.ty.clone()),
            (
                vec![(ClosureFixture::unknown(3), ClosureFixture::text())],
                Type::shared(ClosureFixture::text())
            )
        );
    }

    struct ClosureArgumentSource {
        program: TypedProgram,
    }

    impl ClosureArgumentSource {
        const PASSED_CLOSURE: &str = "(type apply (fn ((fn ((ref i64)) i64) (ref i64)) i64))
(defn apply (f n) (f n))

(defn main ()
  (local n 4)
  (println (apply (fn (m) (+ m 1)) (ref n))))";

        fn new() -> Self {
            Self {
                program: TypedSource::expand(Self::PASSED_CLOSURE).typed(),
            }
        }

        fn parameter(&self, name: &str) -> &TypedBinder {
            self.program
                .entry_module()
                .definitions
                .iter()
                .flat_map(|definition| Self::closures_within(&definition.value))
                .flat_map(|closure| &closure.params)
                .find(|parameter| self.program.bindings.get(parameter.binding).name() == name)
                .unwrap_or_else(|| panic!("a closure takes the parameter `{name}`"))
        }

        fn closures_within(value: &TypedExpr) -> Vec<&TypedLambda> {
            let nested = value.children().into_iter().flat_map(Self::closures_within);
            match &value.kind {
                TypedExprKind::Fn(lambda) => {
                    std::iter::once(lambda.as_ref()).chain(nested).collect()
                }
                _ => nested.collect(),
            }
        }
    }

    #[test]
    fn a_closure_argument_parameter_is_written_by_the_callee_signature() {
        let source = ClosureArgumentSource::new();

        let parameter = source.parameter("m");

        assert!(parameter.annotated);
    }
}
