use std::rc::Rc;

use super::{
    AnnotationLowering, Body, BodyTyping, ClosureArguments, ClosureResultViewing, CopyDemands,
    ExpectedFunction, ExpressionForm, FunctionFrames, LocalScope, Obligations, ShallowResolution,
    TypeFitting, Unknowns,
};
use crate::core::{Binder, Lambda};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::access::FormContext;
use crate::types::expectation::Expectation;
use crate::types::function_frame::FunctionFrame;
use crate::types::inferred_span::{InferredSpan, InferredSpanHolder};
use crate::types::recur_target::RecurTarget;
use crate::types::result_span::ResultSpan;
use crate::types::returned_call::ReturnedCall;
use crate::types::ty::Type;
use crate::types::typed::{TypedBinder, TypedBlock, TypedExpr, TypedExprKind, TypedLambda};
use crate::types::written_parameters::WrittenExtent;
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
            let extent = self.written_extent_of(param);
            params.push(ParameterBinding::new(context).bind(param, expected, extent)?);
        }
        Ok(params)
    }

    fn written_extent_of(&self, param: &Binder) -> WrittenExtent {
        match (&param.annotation, &self.expected) {
            (Some(annotation), _) => WrittenExtent::of_text(annotation),
            (None, Some(expected)) => expected.extent_of_parameters(),
            (None, None) => WrittenExtent::Nowhere,
        }
    }

    fn expected_parameter(&self, position: usize) -> Option<ExpectedParameter<'_>> {
        let expected = self.expected.as_ref()?;
        let parameter = expected.parameters.get(position)?;
        Some(if expected.writes_parameters() {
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

    fn written_parameters(&self) -> Vec<WrittenExtent> {
        (self.lambda.params.iter())
            .map(|param| self.written_extent_of(param))
            .collect()
    }

    fn expected_tail<'t>(&self, result: &'t Type) -> Expectation<'t> {
        match &self.expected {
            Some(expected) => Expectation {
                expected: result,
                context: expected.context.clone(),
                origin: expected.origin.of_result(),
                extent: expected.extent_of_parts,
            },
            None => Expectation::plain(result),
        }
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
        let target = RecurTarget {
            parameters: Self::parameter_types(params),
            written: self.written_parameters(),
            result: result.clone(),
        };
        let frame = FunctionFrame::new(target, ReturnedCall::of(self.lambda));
        let inferred = context.within_frame(frame, |context| {
            InferredSpan::around(context, self.span, |context| {
                let tail = self.expected_tail(result);
                Body::new(&self.lambda.body).type_with(context, Some(tail))
            })
        });
        let (body, found) = inferred?;
        let result_span = ResultSpan::of_block(&body).unwrap_or(self.span);
        context.fit(self.expected_tail(result), &found, result_span)?;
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
        extent: WrittenExtent,
    ) -> Result<TypedBinder, Diagnostic> {
        let ty = match (&param.annotation, &expected) {
            (Some(annotation), _) => self.context.lower_annotation(annotation)?,
            (None, Some(expected)) => expected.ty().clone(),
            (None, None) => self.context.fresh(),
        };
        (self.context).bind_local(param.binding, ty.clone(), extent);
        (self.context).require_copy_when_copied_again(param.binding, &ty);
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
            has_annotation: param.annotation.is_some(),
            bound_by: None,
        })
    }
}

impl<C: FormContext> ClosureArguments for C {
    fn type_closure_argument(
        &mut self,
        lambda: &Lambda,
        span: Span,
        expected: ExpectedFunction<'_>,
    ) -> Result<TypedExpr, Diagnostic> {
        ClosureLiteral::new(lambda, span, Some(expected)).type_against(self, None)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::PrimitiveType;
    use crate::typed_fixtures::TypedSource;
    use crate::types::ClosureKind;
    use crate::types::TypedProgram;
    use crate::types::expectation::ExpectedOrigin;
    use crate::types::forms::closure_fixture::ClosureFixture;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::ty::Type;
    use crate::types::typed::{TypedBinder, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda};
    use crate::types::written_parameters::WrittenExtent;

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
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert_eq!(ClosureFixture::parameter_types(&typed), parameters.to_vec());
    }

    #[test]
    fn a_written_parameter_type_wins_over_the_expected_one() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text()];
        let result = ClosureFixture::text();
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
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
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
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
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
        fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert_eq!(fixture.copies, vec![ClosureFixture::number()]);
    }

    #[test]
    fn a_parameter_written_by_a_known_signature_type_counts_as_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [Type::shared(ClosureFixture::text())];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Signature);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        let binder = ClosureFixture::binder(&typed);
        assert_eq!((binder.annotated, binder.written_view), (true, true));
        assert!(!binder.has_annotation);
    }

    #[test]
    fn a_parameter_of_an_unwritten_expectation_is_not_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [Type::shared(ClosureFixture::text())];
        let result = ClosureFixture::text();
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        let binder = ClosureFixture::binder(&typed);
        assert_eq!((binder.annotated, binder.written_view), (false, false));
    }

    #[test]
    fn a_parameter_of_an_unknown_signature_type_is_not_annotated() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::unknown(0)];
        let result = ClosureFixture::text();
        let expected = ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Signature);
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
        let expected = ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Signature);
        let typed = fixture.type_closure(ClosureFixture::unannotated(), Some(expected));
        assert!(ClosureFixture::binder(&typed).annotated);
    }

    #[test]
    fn a_written_parameter_counts_as_annotated() {
        let mut fixture = ClosureFixture::default();
        let written = ClosureFixture::parameter(ClosureFixture::FIRST, Some(PrimitiveType::I64));
        let typed = fixture.type_closure(vec![written], None);
        let binder = ClosureFixture::binder(&typed);
        assert!(binder.annotated && binder.has_annotation);
    }

    #[test]
    fn only_a_signature_writes_the_extent_of_an_unannotated_parameter() {
        let extents = [
            ExpectedOrigin::Signature,
            ExpectedOrigin::CalleeParameter,
            ExpectedOrigin::Surroundings,
        ]
        .map(ClosureFixture::extent_of_unannotated);
        assert_eq!(
            extents,
            [
                WrittenExtent::Whole,
                WrittenExtent::Nowhere,
                WrittenExtent::Nowhere
            ]
        );
    }

    #[test]
    fn an_annotation_writes_the_extent_of_its_parameter() {
        let mut fixture = ClosureFixture::default();
        let written = ClosureFixture::parameter(ClosureFixture::FIRST, Some(PrimitiveType::I64));
        fixture.type_closure(vec![written], None);
        let extent = (ClosureFixture::FIRST, WrittenExtent::Whole);
        assert_eq!(fixture.written, [extent]);
        assert_eq!(fixture.frames[0].written, [WrittenExtent::Whole]);
    }

    #[test]
    fn an_unexpected_closure_writes_no_unannotated_parameter() {
        let mut fixture = ClosureFixture::default();
        fixture.type_closure(ClosureFixture::unannotated(), None);
        assert_eq!(fixture.frames[0].written, [WrittenExtent::Nowhere; 2]);
    }

    #[test]
    fn the_body_is_typed_in_a_frame_of_the_parameters_and_result() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text(), ClosureFixture::number()];
        let result = ClosureFixture::number();
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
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
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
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
    fn only_the_tail_of_a_signed_closure_is_signed() {
        let origins = [ExpectedOrigin::Signature, ExpectedOrigin::CalleeParameter]
            .map(ClosureFixture::origin_of_tail);
        assert_eq!(
            origins,
            [
                Some(ExpectedOrigin::Signature),
                Some(ExpectedOrigin::Surroundings)
            ]
        );
    }

    #[test]
    fn the_tail_is_fitted_to_the_result_in_the_expected_context() {
        let mut fixture = ClosureFixture::default();
        let parameters = [ClosureFixture::text()];
        let result = ClosureFixture::number();
        let expected =
            ClosureFixture::expecting(&parameters, &result, ExpectedOrigin::Surroundings);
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
