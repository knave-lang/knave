use super::closure_hold::ClosureHold;
use super::closure_holds::ClosureHolds;
use super::held_closures::HeldClosures;
use super::let_annotation::LetAnnotation;
use super::let_binder::LetBinder;
use super::plan::EmitPlan;
use super::shared_functions::SharedLets;
use super::written_closures::WrittenClosures;
use crate::types::{
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedMatch,
    TypedProgram,
};

pub(super) struct UnnamedClosures<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    unsearched: Option<&'a TypedExpr>,
    holds: ClosureHolds<'a>,
    shared_lets: SharedLets,
}

impl<'a> UnnamedClosures<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
            unsearched: None,
            holds: ClosureHolds::new(program, plan),
            shared_lets: SharedLets::default(),
        }
    }

    pub(super) fn within(self, definition: &'a TypedExpr) -> Self {
        Self {
            unsearched: Some(definition),
            ..self
        }
    }

    pub(super) fn annotated(&mut self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        let binder = LetBinder::new(self.program, self.plan).annotated(binder, value);
        if !value.ty.holds_function() {
            return binder;
        }
        self.search_definition();
        if let Some(shared) = self.shared_lets.annotated(&binder) {
            return shared;
        }
        TypedBinder {
            ty: WrittenClosures::new(self.holds.of(value.let_block_value().unwrap_or(value)))
                .in_type(&binder.ty),
            ..binder
        }
    }

    pub(super) fn shared(&mut self, binder: &TypedBinder) -> TypedBinder {
        if binder.ty.holds_function() {
            self.search_definition();
        }
        (self.shared_lets.annotated(binder)).unwrap_or_else(|| binder.clone())
    }

    fn search_definition(&mut self) {
        if let Some(definition) = self.unsearched.take() {
            self.shared_lets = SharedLets::of(self.program, self.plan, definition);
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
        let is_shared = self.shared_lets.annotated(&binder).is_some();
        if is_shared || LetAnnotation::new(self.program).is_emitted(&binder) {
            HeldClosures::all(&binder.ty, ClosureHold::Settled)
        } else {
            self.holds.of(value)
        }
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
