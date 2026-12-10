use std::rc::Rc;

use super::{
    Bindings, Body, BodyTyping, ChildTyping, ExpressionForm, LiteralChecks, MatchJudging,
    PatternLowering, ReferencePeelings, ShallowResolution, SmallCopies, TypeArguments, TypeFitting,
    TypeUnification, UnknownResolution, VariantOwners,
};
use crate::core::{Arm, BindingId, Expr, Literal, Pattern, PatternKind, PrimitiveType};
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
        C: ReferencePeelings + ShallowResolution + TypeArguments + TypeFitting,
        C: VariantOwners + Bindings,
    {
        let matched = context.peel_references(scrutinee);
        let Type::Var(_) = context.shallow(&matched) else {
            return Ok(());
        };
        let Some(owner) = MatchedEnumGuess::of(self.arms, context).owner(context)? else {
            return Ok(());
        };
        let expected = Type::Named(owner, context.fresh_arguments(owner));
        context.fit(Expectation::plain(&expected), &matched, span)
    }

    fn pattern_type(&self, scrutinee: &Type) -> Type {
        if self.has_string_arm() && Self::is_string_value(scrutinee) {
            Type::str_ref()
        } else {
            scrutinee.clone()
        }
    }

    fn has_string_arm(&self) -> bool {
        self.arms
            .iter()
            .any(|arm| matches!(arm.pattern.kind, PatternKind::Literal(Literal::String(_))))
    }

    fn is_string_value(ty: &Type) -> bool {
        match ty {
            Type::Primitive(PrimitiveType::String) => true,
            Type::Ref(_, inner) => matches!(inner.as_ref(), Type::Primitive(PrimitiveType::String)),
            _ => false,
        }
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
        + ReferencePeelings
        + ShallowResolution
        + TypeArguments
        + VariantOwners
        + Bindings,
{
    fn type_against(
        &self,
        context: &mut C,
        hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(self.value)?;
        self.bind_matched_enum(context, &value.ty, value.span)?;
        let expectations = ArmExpectations {
            pattern: self.pattern_type(&value.ty),
            body: hint.map(|hint| hint.expected),
        };
        let (arms, ty) = self.type_arms(context, &expectations)?.into_parts();
        let unguarded_exhaustive = context.report_coverage(&value.ty, &arms, self.span);
        Ok(TypedExpr {
            kind: TypedExprKind::Control(TypedControl::Match(TypedMatch {
                value: Box::new(value),
                arms,
                unguarded_exhaustive,
            })),
            ty,
            span: self.span,
        })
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
        self.first.get_or_insert_with(|| (name, pattern.span));
    }
}
