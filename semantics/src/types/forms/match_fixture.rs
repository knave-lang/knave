use std::rc::Rc;

use super::pattern_match::PatternMatch;
use crate::core::{
    Arm, BindingId, BindingKind, Block, BodyItem, Expr, Literal, Pattern, PatternArguments,
    PatternKind, PrimitiveType, TypeExpr,
};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::arm_coverage::ArmCoverage;
use crate::types::bounds::BoundOrigins;
use crate::types::expectation::Expectation;
use crate::types::forms::form_fixtures::FormFixtures;
use crate::types::forms::{
    AnnotationLowering, Bindings, ChildTyping, CopyDemands, ExpectedChildTyping, ExpressionForm,
    LiteralChecks, LocalScope, MatchJudging, NamedResults, Obligations, PatternLowering,
    ReferenceLayers, ShallowResolution, SmallCopies, TextViewing, TypeArguments, TypeFitting,
    TypeUnification, UnknownResolution, VariantOwners,
};
use crate::types::generalization::EnclosingScope;
use crate::types::problems::OwnerName;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArm, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedPattern,
    TypedPatternKind,
};
use crate::types::unifier::{Unifier, UnifyError};
use crate::types::written_parameters::WrittenExtent;

pub(in crate::types) const SHAPE: BindingId = BindingId::from_index(10);
pub(in crate::types) const COLOR: BindingId = BindingId::from_index(11);
pub(in crate::types) const CIRCLE: BindingId = BindingId::from_index(20);
pub(in crate::types) const RED: BindingId = BindingId::from_index(22);
pub(in crate::types) const MATCH_AT: usize = 90;
const PATTERN_OFFSET: usize = 50;
const ARM_OFFSET: usize = 70;

pub(in crate::types) struct Fit {
    pub(in crate::types) expected: Type,
    pub(in crate::types) found: Type,
    pub(in crate::types) span: Span,
}

#[derive(Default)]
pub(in crate::types) struct MatchFixture {
    pub(in crate::types) unifier: Unifier,
    pub(in crate::types) child_types: Vec<Type>,
    pub(in crate::types) lowered: Vec<Type>,
    pub(in crate::types) tails: Vec<Type>,
    pub(in crate::types) fits: Vec<Fit>,
    pub(in crate::types) coverage_spans: Vec<Span>,
    pub(in crate::types) exhaustive_without_guards: bool,
}

impl MatchFixture {
    pub(in crate::types) fn type_match(
        &mut self,
        scrutinee: Type,
        arms: Vec<(PatternKind, Type)>,
    ) -> Result<TypedExpr, Diagnostic> {
        self.type_match_with_hint(scrutinee, arms, None)
    }

    pub(in crate::types) fn type_match_with_hint(
        &mut self,
        scrutinee: Type,
        arms: Vec<(PatternKind, Type)>,
        hint: Option<&Type>,
    ) -> Result<TypedExpr, Diagnostic> {
        self.child_types = vec![scrutinee];
        let arms: Vec<Arm> = arms
            .into_iter()
            .map(|(pattern, body_type)| {
                self.child_types.push(body_type);
                Self::arm(pattern, self.child_types.len() - 1)
            })
            .collect();
        let value = FormFixtures::leaf_at(Literal::Bool(true), 0);
        PatternMatch::new(&value, &arms, FormFixtures::span_at(MATCH_AT))
            .type_against(self, hint.map(Expectation::plain))
    }

    fn arm(pattern: PatternKind, at: usize) -> Arm {
        let body = FormFixtures::leaf_at(Literal::Bool(true), at);
        Arm {
            pattern: Pattern {
                kind: pattern,
                span: Self::pattern_span(at),
            },
            body: Block {
                items: vec![BodyItem::Expr(body)],
            },
            span: FormFixtures::span_at(ARM_OFFSET + at),
        }
    }

    pub(in crate::types) fn pattern_span(at: usize) -> Span {
        FormFixtures::span_at(PATTERN_OFFSET + at)
    }

    pub(in crate::types) fn short(name: &str, candidates: Vec<BindingId>) -> PatternKind {
        PatternKind::ShortVariant {
            name: Rc::from(name),
            candidates,
            arguments: PatternArguments { parts: Vec::new() },
        }
    }

    pub(in crate::types) fn bare(candidates: Vec<BindingId>) -> PatternKind {
        PatternKind::BareName {
            name: Rc::from("Circle"),
            binding: CIRCLE,
            candidates,
            outer: None,
        }
    }

    pub(in crate::types) fn variant(binding: BindingId) -> PatternKind {
        PatternKind::Variant(binding, PatternArguments { parts: Vec::new() })
    }

    pub(in crate::types) fn integer() -> Type {
        Type::Primitive(PrimitiveType::I64)
    }

    pub(in crate::types) fn text() -> Type {
        Type::Primitive(PrimitiveType::String)
    }

    pub(in crate::types) fn typed_match(typed: &TypedExpr) -> &TypedMatch {
        let TypedExprKind::Control(TypedControl::Match(typed_match)) = &typed.kind else {
            panic!("a pattern match types a match")
        };
        typed_match
    }

    pub(in crate::types) fn result_of(arm: &TypedArm) -> &TypedExpr {
        let Some(TypedBodyItem::Expr(value)) = arm.body.items.last() else {
            panic!("each fixture arm ends with an expression")
        };
        value
    }

    pub(in crate::types) fn is_copied_out(arm: &TypedArm) -> bool {
        matches!(Self::result_of(arm).kind, TypedExprKind::Deref(_))
    }

    fn typed_child(&self, child: &Expr) -> TypedExpr {
        let ty = self.child_types[child.span().range().start].clone();
        TypedExpr {
            span: child.span(),
            ..FormFixtures::typed_leaf(Literal::Bool(true), ty)
        }
    }
}

impl ChildTyping for MatchFixture {
    fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
        Ok(self.typed_child(child))
    }
}

impl ExpectedChildTyping for MatchFixture {
    fn type_child_guided_by(
        &mut self,
        _child: &Expr,
        _expectation: &Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        unreachable!("a match fits each tail")
    }

    fn type_child_against(
        &mut self,
        child: &Expr,
        expectation: Expectation,
    ) -> Result<TypedExpr, Diagnostic> {
        self.tails.push(expectation.expected.clone());
        Ok(self.typed_child(child))
    }
}

impl AnnotationLowering for MatchFixture {
    fn lower_annotation(&mut self, _annotation: &TypeExpr) -> Result<Type, Diagnostic> {
        panic!("the fixture's arms write no annotation")
    }
}

impl LocalScope for MatchFixture {
    fn bind_local(&mut self, _binding: BindingId, _ty: Type, _extent: WrittenExtent) {
        panic!("the fixture's arms bind no local")
    }
}

impl NamedResults for MatchFixture {
    fn enclosing_macro_scope(&self) -> Option<EnclosingScope> {
        None
    }

    fn settled_result(&mut self, _ty: &Type, _enclosing: &EnclosingScope) -> Option<Type> {
        unreachable!("the fixture types no macro code")
    }
}

impl Obligations for MatchFixture {
    fn require_copy(&mut self, _value: &Type, _origins: BoundOrigins) {
        panic!("the fixture's arms copy no local")
    }
}

impl CopyDemands for MatchFixture {
    fn copied_again_at(&self, _binding: BindingId) -> Option<Span> {
        panic!("the fixture's arms bind no local")
    }
}

impl PatternLowering for MatchFixture {
    fn lower_pattern(
        &mut self,
        pattern: &Pattern,
        matched: &Type,
    ) -> Result<TypedPattern, Diagnostic> {
        self.lowered.push(matched.clone());
        Ok(TypedPattern {
            kind: TypedPatternKind::Wildcard,
            boxed: false,
            span: pattern.span,
        })
    }
}

impl MatchJudging for MatchFixture {
    fn report_coverage(&mut self, _matched: &Type, _arms: &[TypedArm], span: Span) -> ArmCoverage {
        self.coverage_spans.push(span);
        ArmCoverage {
            exhaustive_without_guards: self.exhaustive_without_guards,
            ..ArmCoverage::default()
        }
    }
}

impl TypeFitting for MatchFixture {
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
        });
        let _ = self.unifier.unify(expectation.expected, found, span);
        Ok(())
    }
}

impl UnknownResolution for MatchFixture {
    fn resolve(&self, value: &Type) -> Type {
        self.unifier.resolve(value)
    }
}

impl ShallowResolution for MatchFixture {
    fn shallow(&self, value: &Type) -> Type {
        self.unifier.shallow(value)
    }
}

impl TypeUnification for MatchFixture {
    fn unify(&mut self, left: &Type, right: &Type, span: Span) -> Result<(), UnifyError> {
        self.unifier.unify(left, right, span)
    }
}

impl LiteralChecks for MatchFixture {
    fn is_literal(&self, value: &Type) -> bool {
        matches!(value, Type::Var(var) if self.unifier.literal_kind(*var).is_some())
    }
}

impl SmallCopies for MatchFixture {
    fn is_small_copy(&self, value: &Type) -> bool {
        matches!(value, Type::Primitive(primitive) if *primitive != PrimitiveType::String)
    }
}

impl ReferenceLayers for MatchFixture {
    fn referent(&self, value: &Type) -> Type {
        match value {
            Type::Ref(_, inner) => self.referent(inner),
            _ => value.clone(),
        }
    }
}

impl TypeArguments for MatchFixture {
    fn fresh_arguments(&mut self, _owner: BindingId) -> Vec<Type> {
        Vec::new()
    }
}

impl VariantOwners for MatchFixture {
    fn variant_owner(&mut self, variant: BindingId) -> BindingId {
        if variant == RED { COLOR } else { SHAPE }
    }

    fn variant_name(&mut self, _variant: BindingId) -> Rc<str> {
        Rc::from("Circle")
    }
}

impl TextViewing for MatchFixture {
    fn viewed_text(&mut self, value: TypedExpr) -> Result<TypedExpr, Diagnostic> {
        Ok(TypedExpr {
            ty: Type::str_ref(),
            ..value
        })
    }
}

impl Bindings for MatchFixture {
    fn binding_name(&self, binding: BindingId) -> String {
        if binding == SHAPE { "Shape" } else { "Color" }.to_string()
    }

    fn shown_name(&self, binding: BindingId) -> String {
        self.binding_name(binding)
    }

    fn owner_name(&self, binding: BindingId) -> OwnerName {
        OwnerName::unqualified(&self.binding_name(binding))
    }

    fn binding_kind(&self, _binding: BindingId) -> BindingKind {
        panic!("the form reads only binding names")
    }
}
