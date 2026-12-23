use std::rc::Rc;

use super::{
    Bindings, Body, BodyTyping, ChildTyping, ExpressionForm, LiteralChecks, MatchJudging,
    MatchedText, PatternLowering, ReferenceLayers, ShallowResolution, SmallCopies, TextViewing,
    TypeArguments, TypeFitting, TypeUnification, UnknownResolution, VariantOwners,
};
use crate::core::{Arm, BindingId, Expr, Pattern, PatternKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::problems::TypeProblems;
use crate::types::result_span::ResultSpan;
use crate::types::ty::Type;
use crate::types::typed::{
    TypedArm, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
};

pub(in crate::types) struct PatternMatch<'e> {
    value: &'e Expr,
    arms: &'e [Arm],
    span: Span,
}

impl<'e> PatternMatch<'e> {
    pub(in crate::types) fn new(value: &'e Expr, arms: &'e [Arm], span: Span) -> Self {
        Self { value, arms, span }
    }
}

impl<C> ExpressionForm<C> for PatternMatch<'_>
where
    C: ChildTyping
        + BodyTyping
        + PatternLowering
        + MatchJudging
        + TypeFitting
        + UnknownResolution
        + TypeUnification
        + LiteralChecks
        + SmallCopies
        + ReferenceLayers
        + ShallowResolution
        + TypeArguments
        + VariantOwners
        + Bindings
        + TextViewing,
{
    fn type_against(
        &self,
        context: &mut C,
        hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(self.value)?;
        self.bind_matched_enum(context, &value.ty, value.span)?;
        let value = MatchedText::new(self.arms).viewed(context, value)?;
        let expectations = ArmExpectations {
            pattern: value.ty.clone(),
            body: hint.map(|hint| hint.expected),
        };
        let (arms, ty) = self.type_arms(context, &expectations)?.into_parts();
        let coverage = context.report_coverage(&value.ty, &arms, self.span);
        Ok(TypedExpr {
            kind: TypedExprKind::Control(TypedControl::Match(TypedMatch {
                value: Box::new(value),
                arms,
                coverage: Box::new(coverage),
            })),
            ty,
            span: self.span,
        })
    }
}

impl PatternMatch<'_> {
    fn type_arms<C>(
        &self,
        context: &mut C,
        expectations: &ArmExpectations,
    ) -> Result<ArmResults, Diagnostic>
    where
        C: BodyTyping
            + PatternLowering
            + TypeFitting
            + UnknownResolution
            + TypeUnification
            + LiteralChecks
            + SmallCopies,
    {
        let mut results = ArmResults::default();
        for arm in self.arms {
            let (typed_arm, body_type) = expectations.type_arm(context, arm)?;
            results.record(context, typed_arm, &body_type)?;
        }
        Ok(results)
    }

    fn bind_matched_enum<C>(
        &self,
        context: &mut C,
        scrutinee: &Type,
        span: Span,
    ) -> Result<(), Diagnostic>
    where
        C: ReferenceLayers + ShallowResolution + TypeArguments + TypeFitting,
        C: VariantOwners + Bindings,
    {
        let matched = context.referent(scrutinee);
        let Type::Var(_) = context.shallow(&matched) else {
            return Ok(());
        };
        let Some(owner) = MatchedEnumGuess::of(self.arms, context).owner(context)? else {
            return Ok(());
        };
        let expected = Type::Named(owner, context.fresh_arguments(owner));
        context.fit(Expectation::plain(&expected), &matched, span)
    }
}

struct ArmExpectations<'t> {
    pattern: Type,
    body: Option<&'t Type>,
}

impl ArmExpectations<'_> {
    fn type_arm<C>(&self, context: &mut C, arm: &Arm) -> Result<(TypedArm, Type), Diagnostic>
    where
        C: BodyTyping + PatternLowering,
    {
        let pattern = context.lower_pattern(&arm.pattern, &self.pattern)?;
        let tail = self.body.map(Expectation::plain);
        let (body, body_type) = Body::new(&arm.body).type_with(context, tail)?;
        Ok((
            TypedArm {
                pattern,
                body,
                span: arm.span,
            },
            body_type,
        ))
    }
}

#[derive(Default)]
struct ArmResults {
    arms: Vec<TypedArm>,
    result: Option<Type>,
}

impl ArmResults {
    fn record<C>(
        &mut self,
        context: &mut C,
        mut arm: TypedArm,
        body_type: &Type,
    ) -> Result<(), Diagnostic>
    where
        C: TypeFitting + UnknownResolution + TypeUnification + LiteralChecks + SmallCopies,
    {
        self.fit_result(context, &mut arm, body_type)?;
        self.arms.push(arm);
        Ok(())
    }

    fn fit_result<C>(
        &mut self,
        context: &mut C,
        arm: &mut TypedArm,
        body_type: &Type,
    ) -> Result<(), Diagnostic>
    where
        C: TypeFitting + UnknownResolution + TypeUnification + LiteralChecks + SmallCopies,
    {
        let Some(first) = self.result.clone() else {
            self.result = Some(body_type.clone());
            return Ok(());
        };
        let span = ResultSpan::of_block(&arm.body).unwrap_or(arm.span);
        let earlier = ResultCopy {
            borrowed: &first,
            copied: body_type,
        };
        if let Some(target) = earlier.target(context, span) {
            for earlier_arm in &mut self.arms {
                Self::copy_out(earlier_arm, &target);
            }
            self.result = Some(target);
            return Ok(());
        }
        let later = ResultCopy {
            borrowed: body_type,
            copied: &first,
        };
        if let Some(target) = later.target(context, span) {
            Self::copy_out(arm, &target);
            self.result = Some(target);
            return Ok(());
        }
        context.fit(Expectation::plain(&first), body_type, span)
    }

    fn copy_out(arm: &mut TypedArm, target: &Type) {
        let Some(TypedBodyItem::Expr(value)) = arm.body.items.last_mut() else {
            return;
        };
        let span = value.span;
        *value = TypedExpr {
            kind: TypedExprKind::Deref(Box::new(value.clone())),
            ty: target.clone(),
            span,
        };
    }

    fn into_parts(self) -> (Vec<TypedArm>, Type) {
        (self.arms, self.result.unwrap_or_else(Type::unit))
    }
}

struct ResultCopy<'t> {
    borrowed: &'t Type,
    copied: &'t Type,
}

impl ResultCopy<'_> {
    fn target<C>(&self, context: &mut C, span: Span) -> Option<Type>
    where
        C: UnknownResolution + TypeUnification + LiteralChecks + SmallCopies,
    {
        let Type::Ref(_, inner) = context.resolve(self.borrowed) else {
            return None;
        };
        let value = context.resolve(self.copied);
        let literal = context.is_literal(&value);
        if !literal && !context.is_small_copy(&value) {
            return None;
        }
        context.unify(inner.as_ref(), &value, span).ok()?;
        if literal && matches!(inner.as_ref(), Type::Var(_)) {
            return Some(value);
        }
        let target = context.resolve(&value);
        context.is_small_copy(&target).then_some(target)
    }
}

struct MatchedEnumGuess {
    fitting: Option<Vec<BindingId>>,
    first: Option<(Rc<str>, Span)>,
}

impl MatchedEnumGuess {
    fn of<C: VariantOwners>(arms: &[Arm], context: &mut C) -> Self {
        let mut guess = Self {
            fitting: None,
            first: None,
        };
        for arm in arms {
            guess.collect_arm_candidates(context, &arm.pattern);
        }
        guess
    }

    fn owner<C: Bindings>(self, context: &C) -> Result<Option<BindingId>, Diagnostic> {
        let Some(mut fitting) = self.fitting else {
            return Ok(None);
        };
        fitting.sort();
        fitting.dedup();
        match fitting.as_slice() {
            [] => Ok(None),
            [owner] => Ok(Some(*owner)),
            _ => {
                let (name, span) = self
                    .first
                    .expect("a fitting enum comes from a variant pattern");
                let names: Vec<String> = fitting
                    .iter()
                    .map(|owner| context.binding_name(*owner))
                    .collect();
                Err(TypeProblems::ambiguous_variant(&name, &names, span))
            }
        }
    }

    fn collect_arm_candidates<C: VariantOwners>(&mut self, context: &mut C, pattern: &Pattern) {
        let (name, candidates): (Rc<str>, &[BindingId]) = match &pattern.kind {
            PatternKind::Variant(binding, _) => (
                context.variant_name(*binding),
                std::slice::from_ref(binding),
            ),
            PatternKind::ShortVariant {
                name, candidates, ..
            }
            | PatternKind::BareName {
                name, candidates, ..
            } => (name.clone(), candidates),
            _ => return,
        };
        let owners: Vec<BindingId> = candidates
            .iter()
            .map(|binding| context.variant_owner(*binding))
            .collect();
        self.fitting = Some(match self.fitting.take() {
            Some(current) => current
                .into_iter()
                .filter(|owner| owners.contains(owner))
                .collect(),
            None => owners,
        });
        self.first.get_or_insert((name, pattern.span));
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::PatternMatch;
    use crate::core::{
        Arm, BindingId, BindingKind, Block, BodyItem, Expr, Literal, Pattern, PatternArguments,
        PatternKind, PrimitiveType, TypeExpr,
    };
    use crate::diagnostic::Diagnostic;
    use crate::source::Span;
    use crate::types::arm_coverage::ArmCoverage;
    use crate::types::expectation::Expectation;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{
        AnnotationLowering, Bindings, ChildTyping, ExpectedChildTyping, ExpressionForm,
        LiteralChecks, LocalScope, MatchJudging, PatternLowering, ReferenceLayers,
        ShallowResolution, SmallCopies, TextViewing, TypeArguments, TypeFitting, TypeUnification,
        UnknownResolution, VariantOwners,
    };
    use crate::types::problems::TypeProblems;
    use crate::types::ty::{GenericId, Type};
    use crate::types::typed::{
        TypedArm, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch, TypedPattern,
        TypedPatternKind,
    };
    use crate::types::unifier::{LiteralKind, Unifier, UnifyError};

    const SHAPE: BindingId = BindingId::from_index(10);
    const COLOR: BindingId = BindingId::from_index(11);
    const CIRCLE: BindingId = BindingId::from_index(20);
    const SQUARE: BindingId = BindingId::from_index(21);
    const RED: BindingId = BindingId::from_index(22);
    const MATCH_AT: usize = 90;
    const PATTERN_OFFSET: usize = 50;
    const ARM_OFFSET: usize = 70;

    struct Fit {
        expected: Type,
        found: Type,
        span: Span,
    }

    #[derive(Default)]
    struct MatchFixture {
        unifier: Unifier,
        child_types: Vec<Type>,
        lowered: Vec<Type>,
        tails: Vec<Type>,
        fits: Vec<Fit>,
        coverage_spans: Vec<Span>,
        exhaustive_without_guards: bool,
    }

    impl MatchFixture {
        fn type_match(
            &mut self,
            scrutinee: Type,
            arms: Vec<(PatternKind, Type)>,
        ) -> Result<TypedExpr, Diagnostic> {
            self.type_match_with_hint(scrutinee, arms, None)
        }

        fn type_match_with_hint(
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

        fn pattern_span(at: usize) -> Span {
            FormFixtures::span_at(PATTERN_OFFSET + at)
        }

        fn short(name: &str, candidates: Vec<BindingId>) -> PatternKind {
            PatternKind::ShortVariant {
                name: Rc::from(name),
                candidates,
                arguments: PatternArguments { parts: Vec::new() },
            }
        }

        fn bare(candidates: Vec<BindingId>) -> PatternKind {
            PatternKind::BareName {
                name: Rc::from("Circle"),
                binding: CIRCLE,
                candidates,
                outer: None,
            }
        }

        fn variant(binding: BindingId) -> PatternKind {
            PatternKind::Variant(binding, PatternArguments { parts: Vec::new() })
        }

        fn integer() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn text() -> Type {
            Type::Primitive(PrimitiveType::String)
        }

        fn typed_match(typed: &TypedExpr) -> &TypedMatch {
            let TypedExprKind::Control(TypedControl::Match(typed_match)) = &typed.kind else {
                panic!("a pattern match types a match")
            };
            typed_match
        }

        fn result_of(arm: &TypedArm) -> &TypedExpr {
            let Some(TypedBodyItem::Expr(value)) = arm.body.items.last() else {
                panic!("each fixture arm ends with an expression")
            };
            value
        }

        fn is_copied_out(arm: &TypedArm) -> bool {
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

    #[test]
    fn each_arm_lowers_its_pattern_against_the_matched_type() {
        let mut fixture = MatchFixture::default();
        let arms = vec![(PatternKind::Wildcard, Type::bool()); 2];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(fixture.lowered, vec![Type::bool(), Type::bool()]);
        assert_eq!(typed.ty, Type::bool());
    }

    #[test]
    fn a_match_without_arms_is_unit() {
        let typed = MatchFixture::default()
            .type_match(Type::bool(), Vec::new())
            .unwrap();
        assert_eq!(typed.ty, Type::unit());
    }

    #[test]
    fn a_string_literal_arm_matches_a_string_as_str() {
        let mut fixture = MatchFixture::default();
        let text = PatternKind::Literal(Literal::String(Rc::from("x")));
        let arms = vec![(PatternKind::Wildcard, Type::bool()), (text, Type::bool())];
        fixture.type_match(MatchFixture::text(), arms).unwrap();
        assert_eq!(fixture.lowered, vec![Type::str_ref(), Type::str_ref()]);
    }

    #[test]
    fn a_string_literal_arm_matches_a_borrowed_string_as_str() {
        let mut fixture = MatchFixture::default();
        let text = PatternKind::Literal(Literal::String(Rc::from("x")));
        let borrowed = Type::shared(MatchFixture::text());
        fixture
            .type_match(borrowed, vec![(text, Type::bool())])
            .unwrap();
        assert_eq!(fixture.lowered, vec![Type::str_ref()]);
    }

    #[test]
    fn a_string_without_a_string_literal_arm_keeps_its_type() {
        let mut fixture = MatchFixture::default();
        let arms = vec![(PatternKind::Wildcard, Type::bool())];
        fixture.type_match(MatchFixture::text(), arms).unwrap();
        assert_eq!(fixture.lowered, vec![MatchFixture::text()]);
    }

    #[test]
    fn a_string_literal_arm_keeps_a_type_that_is_no_string() {
        let mut fixture = MatchFixture::default();
        let text = PatternKind::Literal(Literal::String(Rc::from("x")));
        fixture
            .type_match(Type::bool(), vec![(text, Type::bool())])
            .unwrap();
        assert_eq!(fixture.lowered, vec![Type::bool()]);
    }

    #[test]
    fn the_hint_is_each_arms_plain_tail_expectation() {
        let mut fixture = MatchFixture::default();
        let arms = vec![(PatternKind::Wildcard, Type::bool()); 2];
        fixture
            .type_match_with_hint(Type::bool(), arms, Some(&Type::bool()))
            .unwrap();
        assert_eq!(fixture.tails, vec![Type::bool(), Type::bool()]);
    }

    #[test]
    fn coverage_is_reported_at_the_match() {
        let mut fixture = MatchFixture::default();
        fixture.type_match(Type::bool(), Vec::new()).unwrap();
        assert_eq!(
            fixture.coverage_spans,
            vec![FormFixtures::span_at(MATCH_AT)]
        );
    }

    #[test]
    fn coverage_decides_unguarded_exhaustiveness() {
        for exhaustive_without_guards in [true, false] {
            let mut fixture = MatchFixture {
                exhaustive_without_guards,
                ..MatchFixture::default()
            };
            let typed = fixture.type_match(Type::bool(), Vec::new()).unwrap();
            let judged = &MatchFixture::typed_match(&typed).coverage;
            assert_eq!(judged.exhaustive_without_guards, exhaustive_without_guards);
        }
    }

    #[test]
    fn a_later_arm_fits_the_first_arms_result_at_its_own_result() {
        let mut fixture = MatchFixture::default();
        let arms = vec![(PatternKind::Wildcard, Type::bool()); 2];
        fixture.type_match(Type::bool(), arms).unwrap();
        let [fit] = fixture.fits.as_slice() else {
            panic!("only the second arm fits")
        };
        assert_eq!((&fit.expected, &fit.found), (&Type::bool(), &Type::bool()));
        assert_eq!(fit.span, FormFixtures::span_at(2));
    }

    #[test]
    fn a_small_value_copies_out_of_earlier_borrowed_arms() {
        let mut fixture = MatchFixture::default();
        let integer = MatchFixture::integer();
        let arms = vec![
            (PatternKind::Wildcard, Type::shared(integer.clone())),
            (PatternKind::Wildcard, Type::shared(integer.clone())),
            (PatternKind::Wildcard, integer.clone()),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        let arms = &MatchFixture::typed_match(&typed).arms;
        assert_eq!(typed.ty, integer);
        assert!(arms.iter().take(2).all(MatchFixture::is_copied_out));
        assert_eq!(MatchFixture::result_of(&arms[0]).ty, integer);
        assert!(!MatchFixture::is_copied_out(&arms[2]));
    }

    #[test]
    fn a_borrowed_later_arm_copies_out_its_small_value() {
        let mut fixture = MatchFixture::default();
        let integer = MatchFixture::integer();
        let arms = vec![
            (PatternKind::Wildcard, integer.clone()),
            (PatternKind::Wildcard, Type::shared(integer.clone())),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        let arms = &MatchFixture::typed_match(&typed).arms;
        assert_eq!(typed.ty, integer);
        assert!(!MatchFixture::is_copied_out(&arms[0]));
        assert!(MatchFixture::is_copied_out(&arms[1]));
        assert!(fixture.fits.is_empty());
    }

    #[test]
    fn a_large_value_does_not_copy_out_of_a_borrowed_arm() {
        let mut fixture = MatchFixture::default();
        let borrowed = Type::shared(MatchFixture::text());
        let arms = vec![
            (PatternKind::Wildcard, borrowed.clone()),
            (PatternKind::Wildcard, MatchFixture::text()),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(typed.ty, borrowed);
        assert_eq!(fixture.fits.len(), 1);
    }

    #[test]
    fn a_value_of_another_type_does_not_copy_out_of_a_borrowed_arm() {
        let mut fixture = MatchFixture::default();
        let borrowed = Type::shared(MatchFixture::integer());
        let arms = vec![
            (PatternKind::Wildcard, borrowed.clone()),
            (PatternKind::Wildcard, Type::bool()),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(typed.ty, borrowed);
        assert_eq!(fixture.fits.len(), 1);
    }

    #[test]
    fn a_literal_copies_out_of_a_borrowed_small_value() {
        let mut fixture = MatchFixture::default();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        let arms = vec![
            (PatternKind::Wildcard, Type::shared(MatchFixture::integer())),
            (PatternKind::Wildcard, literal),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(typed.ty, MatchFixture::integer());
        assert!(MatchFixture::is_copied_out(
            &MatchFixture::typed_match(&typed).arms[0]
        ));
    }

    #[test]
    fn a_literal_copies_out_of_a_borrowed_unknown_as_the_literal() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        let arms = vec![
            (PatternKind::Wildcard, Type::shared(unknown)),
            (PatternKind::Wildcard, literal),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert!(fixture.is_literal(&typed.ty));
        assert!(MatchFixture::is_copied_out(
            &MatchFixture::typed_match(&typed).arms[0]
        ));
    }

    #[test]
    fn a_literal_does_not_copy_out_of_a_borrowed_large_value() {
        let mut fixture = MatchFixture::default();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        let borrowed = Type::shared(MatchFixture::text());
        let arms = vec![
            (PatternKind::Wildcard, borrowed.clone()),
            (PatternKind::Wildcard, literal),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(typed.ty, borrowed);
    }

    #[test]
    fn a_literal_does_not_copy_out_of_a_borrowed_generic_that_is_no_small_copy() {
        let mut fixture = MatchFixture::default();
        let literal = fixture.unifier.fresh_literal(LiteralKind::Integer);
        let borrowed = Type::shared(Type::Generic(GenericId::new(0)));
        let arms = vec![
            (PatternKind::Wildcard, borrowed.clone()),
            (PatternKind::Wildcard, literal),
        ];
        let typed = fixture.type_match(Type::bool(), arms).unwrap();
        assert_eq!(typed.ty, borrowed);
    }

    #[test]
    fn an_unknown_matched_type_takes_the_enum_of_a_variant_arm() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(MatchFixture::variant(CIRCLE), Type::bool())];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(SHAPE, Vec::new()));
        assert_eq!(fixture.fits[0].span, FormFixtures::span_at(0));
    }

    #[test]
    fn a_borrowed_unknown_takes_the_enum_of_a_variant_arm() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(MatchFixture::variant(CIRCLE), Type::bool())];
        fixture
            .type_match(Type::shared(unknown.clone()), arms)
            .unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(SHAPE, Vec::new()));
    }

    #[test]
    fn a_short_variant_arm_names_the_enum_of_its_candidate() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(MatchFixture::short("Red", vec![RED]), Type::bool())];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(COLOR, Vec::new()));
    }

    #[test]
    fn a_bare_name_arm_names_the_enum_of_its_candidate() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(MatchFixture::bare(vec![CIRCLE]), Type::bool())];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(SHAPE, Vec::new()));
    }

    #[test]
    fn candidates_of_one_enum_name_it_once() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(
            MatchFixture::short("Dot", vec![CIRCLE, SQUARE]),
            Type::bool(),
        )];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(SHAPE, Vec::new()));
    }

    #[test]
    fn the_enum_is_the_one_that_every_variant_arm_fits() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![
            (MatchFixture::short("Red", vec![RED]), Type::bool()),
            (MatchFixture::short("Dot", vec![CIRCLE, RED]), Type::bool()),
        ];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), Type::Named(COLOR, Vec::new()));
    }

    #[test]
    fn variant_arms_of_no_common_enum_leave_the_matched_type_unknown() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![
            (MatchFixture::variant(CIRCLE), Type::bool()),
            (MatchFixture::short("Red", vec![RED]), Type::bool()),
        ];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), unknown);
    }

    #[test]
    fn arms_without_variants_leave_the_matched_type_unknown() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let arms = vec![(PatternKind::Wildcard, Type::bool())];
        fixture.type_match(unknown.clone(), arms).unwrap();
        assert_eq!(fixture.resolve(&unknown), unknown);
    }

    #[test]
    fn a_known_matched_type_takes_no_enum_from_its_arms() {
        let mut fixture = MatchFixture::default();
        let arms = vec![(MatchFixture::variant(CIRCLE), Type::bool())];
        fixture.type_match(Type::bool(), arms).unwrap();
        assert!(fixture.fits.is_empty());
    }

    #[test]
    fn variant_arms_that_fit_two_enums_are_ambiguous_at_the_first() {
        let mut fixture = MatchFixture::default();
        let unknown = fixture.unifier.fresh();
        let dot = || MatchFixture::short("Dot", vec![CIRCLE, RED]);
        let arms = vec![(dot(), Type::bool()), (dot(), Type::bool())];
        let Err(found) = fixture.type_match(unknown, arms) else {
            panic!("the arms fit two enums")
        };
        let names = ["Shape".to_string(), "Color".to_string()];
        let expected =
            TypeProblems::ambiguous_variant("Dot", &names, MatchFixture::pattern_span(1));
        assert_eq!(format!("{found:?}"), format!("{expected:?}"));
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
        fn bind_local(&mut self, _binding: BindingId, _ty: Type) {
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
        fn report_coverage(
            &mut self,
            _matched: &Type,
            _arms: &[TypedArm],
            span: Span,
        ) -> ArmCoverage {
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

        fn binding_kind(&self, _binding: BindingId) -> BindingKind {
            panic!("the form reads only binding names")
        }
    }
}
