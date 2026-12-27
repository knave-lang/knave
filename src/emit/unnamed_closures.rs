use super::closure_hold::ClosureHold;
use super::closure_holds::ClosureHolds;
use super::held_closures::HeldClosures;
use super::let_annotation::LetAnnotation;
use super::let_binder::LetBinder;
use super::plan::EmitPlan;
use super::written_closures::WrittenClosures;
use crate::core::BindingId;
use crate::types::{
    Type, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedMatch, TypedProgram,
};

pub(super) struct UnnamedClosures<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    definition: Option<&'a TypedExpr>,
    unsearched: Option<&'a TypedExpr>,
    holds: ClosureHolds<'a>,
}

impl<'a> UnnamedClosures<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            definition: None,
            unsearched: None,
            holds: ClosureHolds::new(program, plan),
        }
    }

    pub(super) fn within(self, definition: &'a TypedExpr) -> Self {
        Self {
            definition: Some(definition),
            unsearched: Some(definition),
            ..self
        }
    }

    pub(super) fn annotated(&mut self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        let binder = LetBinder::new(self.program, self.plan).annotated(binder, value);
        if !value.ty.holds_function() {
            return binder;
        }
        TypedBinder {
            ty: self.left_out_of(&binder.ty, value),
            ..binder
        }
    }

    pub(super) fn left_out_of(&mut self, ty: &Type, value: &TypedExpr) -> Type {
        self.record_unsearched();
        WrittenClosures::new(self.of_bound(value)).in_type(ty)
    }

    pub(super) fn coerces(&mut self, function: &TypedExpr) -> bool {
        self.record_unsearched();
        matches!(
            self.holds.of(function),
            HeldClosures::Closure(ClosureHold::Coercible)
        )
    }

    pub(super) fn bound_value(&self, local: BindingId) -> Option<&'a TypedExpr> {
        let (_, value) =
            (self.definition?.let_bindings()).find(|(binder, _)| binder.binding == local)?;
        Some(value.let_block_value().unwrap_or(value))
    }

    fn record_unsearched(&mut self) {
        if let Some(definition) = self.unsearched.take() {
            self.record_locals(definition);
        }
    }

    fn record_locals(&mut self, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.record_block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.record_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.record_match(matched),
            _ => (value.children().into_iter()).for_each(|child| self.record_locals(child)),
        }
    }

    fn record_block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            self.record_locals(item.expr());
            if let TypedBodyItem::Let(binder, value) = item
                && value.ty.holds_function()
            {
                let held = self.of_let(binder, value);
                self.holds.record(binder.binding, held);
            }
        }
    }

    fn of_let(&self, binder: &TypedBinder, value: &TypedExpr) -> HeldClosures {
        let binder = LetBinder::new(self.program, self.plan).annotated(binder, value);
        if LetAnnotation::new(self.program).is_emitted(&binder) {
            HeldClosures::all(&binder.ty, ClosureHold::Settled)
        } else {
            self.of_bound(value)
        }
    }

    fn of_bound(&self, value: &TypedExpr) -> HeldClosures {
        self.holds.of(value.let_block_value().unwrap_or(value))
    }

    fn record_match(&mut self, matched: &TypedMatch) {
        self.record_locals(&matched.value);
        let held = self.holds.of(&matched.value).moved_whole();
        for arm in &matched.arms {
            if matched.value.ty.holds_function() {
                self.holds.record_pattern(&arm.pattern, &held);
            }
            self.record_block(&arm.body);
        }
    }
}
