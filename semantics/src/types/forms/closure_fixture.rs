use std::rc::Rc;

use super::closure_literal::ClosureLiteral;
use crate::core::{
    Binder, BindingId, Block, BodyItem, Expr, Lambda, LambdaOrigin, Literal, PrimitiveType,
    TypeExpr, TypeExprKind,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::bounds::BoundOrigins;
use crate::types::expectation::{Expectation, ExpectedOrigin};
use crate::types::forms::form_fixtures::FormFixtures;
use crate::types::forms::{
    AnnotationLowering, ChildTyping, ClosureResultViewing, CopyDemands, ExpectedChildTyping,
    ExpectedFunction, ExpressionForm, FunctionFrames, LocalScope, NamedResults, Obligations,
    ShallowResolution, TypeFitting, Unknowns,
};
use crate::types::function_frame::FunctionFrame;
use crate::types::generalization::EnclosingScope;
use crate::types::inferred_span::{InferredSpan, InferredSpanHolder};
use crate::types::problems::MismatchContext;
use crate::types::recur_target::RecurTarget;
use crate::types::ty::{Type, TypeVar};
use crate::types::typed::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda,
};
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) struct Fit {
    pub(in crate::types) expected: Type,
    pub(in crate::types) found: Type,
    pub(in crate::types) span: Span,
    pub(in crate::types) signature: bool,
}

#[derive(Default)]
pub(in crate::types) struct ClosureFixture {
    pub(in crate::types) unknowns: usize,
    pub(in crate::types) copied: Option<BindingId>,
    pub(in crate::types) copies: Vec<Type>,
    pub(in crate::types) bound: Vec<(BindingId, Type)>,
    pub(in crate::types) written: Vec<(BindingId, WrittenExtent)>,
    pub(in crate::types) fits: Vec<Fit>,
    pub(in crate::types) frames: Vec<RecurTarget>,
    pub(in crate::types) tail: Option<(Type, Option<Span>)>,
    pub(in crate::types) tail_origin: Option<ExpectedOrigin>,
    pub(in crate::types) views: Vec<(Type, Type)>,
    pub(in crate::types) solved: Option<(Type, Type)>,
    pub(in crate::types) inferring: InferredSpan,
}

impl ClosureFixture {
    pub(in crate::types) const FIRST: BindingId = BindingId::from_index(0);
    pub(in crate::types) const SECOND: BindingId = BindingId::from_index(1);
    pub(in crate::types) const CLOSURE_AT: usize = 10;
    pub(in crate::types) const TAIL_AT: usize = 20;

    pub(in crate::types) fn type_closure(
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

    pub(in crate::types) fn parameter(
        binding: BindingId,
        annotation: Option<PrimitiveType>,
    ) -> Binder {
        let annotation = annotation.map(|primitive| {
            TypeExpr::new(TypeExprKind::Primitive(primitive), FormFixtures::span())
        });
        Binder {
            binding,
            annotation,
            span: FormFixtures::span(),
        }
    }

    pub(in crate::types) fn unannotated() -> Vec<Binder> {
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

    pub(in crate::types) fn expecting<'a>(
        parameters: &'a [Type],
        result: &'a Type,
        origin: ExpectedOrigin,
    ) -> ExpectedFunction<'a> {
        ExpectedFunction {
            parameters,
            result,
            context: Self::signature(),
            origin,
            extent_of_parts: WrittenExtent::Whole,
        }
    }

    pub(in crate::types) fn extent_of_unannotated(origin: ExpectedOrigin) -> WrittenExtent {
        let mut fixture = Self::default();
        let parameters = [Self::text()];
        let result = Self::text();
        let expected = Self::expecting(&parameters, &result, origin);
        fixture.type_closure(vec![Self::parameter(Self::FIRST, None)], Some(expected));
        fixture.written[0].1
    }

    pub(in crate::types) fn origin_of_tail(origin: ExpectedOrigin) -> Option<ExpectedOrigin> {
        let mut fixture = Self::default();
        let result = Self::text();
        fixture.type_closure(Vec::new(), Some(Self::expecting(&[], &result, origin)));
        fixture.tail_origin
    }

    pub(in crate::types) fn unknown(index: usize) -> Type {
        Type::Var(TypeVar::new(index))
    }

    pub(in crate::types) fn text() -> Type {
        Type::Primitive(PrimitiveType::Str)
    }

    pub(in crate::types) fn number() -> Type {
        Type::Primitive(PrimitiveType::I64)
    }

    pub(in crate::types) fn lambda_of(typed: &TypedExpr) -> &TypedLambda {
        let TypedExprKind::Fn(lambda) = &typed.kind else {
            panic!("a closure types as a function")
        };
        lambda
    }

    pub(in crate::types) fn parameter_types(typed: &TypedExpr) -> Vec<Type> {
        let params = &Self::lambda_of(typed).params;
        params.iter().map(|param| param.ty.clone()).collect()
    }

    pub(in crate::types) fn binder(typed: &TypedExpr) -> &TypedBinder {
        &Self::lambda_of(typed).params[0]
    }

    pub(in crate::types) fn result_fit(&self) -> &Fit {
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
        self.tail_origin = Some(expectation.origin);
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
    fn bind_local(&mut self, binding: BindingId, ty: Type, extent: WrittenExtent) {
        self.bound.push((binding, ty));
        self.written.push((binding, extent));
    }
}

impl NamedResults for ClosureFixture {
    fn enclosing_macro_scope(&self) -> Option<EnclosingScope> {
        None
    }

    fn settled_result(&mut self, _ty: &Type, _enclosing: &EnclosingScope) -> Option<Type> {
        unreachable!("the fixture types no macro code")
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
    fn within_frame<T>(&mut self, frame: FunctionFrame, body: impl FnOnce(&mut Self) -> T) -> T {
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
