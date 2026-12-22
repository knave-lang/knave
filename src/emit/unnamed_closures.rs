use rustc_hash::FxHashSet;

use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::ownership::Subtree;
use crate::types::{
    ReturnedValues, Type, TypeVar, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLeaf, TypedMatch, TypedProgram, TypedStructExpr,
};

pub(super) struct UnnamedClosures<'a> {
    program: &'a TypedProgram,
    unsearched: Option<&'a TypedExpr>,
    locals: FxHashSet<BindingId>,
}

impl<'a> UnnamedClosures<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            unsearched: None,
            locals: FxHashSet::default(),
        }
    }

    pub(super) fn within(program: &'a TypedProgram, definition: &'a TypedExpr) -> Self {
        Self {
            unsearched: Some(definition),
            ..Self::new(program)
        }
    }

    pub(super) fn annotated(
        &mut self,
        plan: &EmitPlan,
        binder: TypedBinder,
        value: &TypedExpr,
    ) -> TypedBinder {
        if !value.ty.holds_function() {
            return binder;
        }
        if let Some(definition) = self.unsearched.take() {
            self.record_locals(plan, definition);
        }
        if !self.are_held_by(plan, value) {
            return binder;
        }
        TypedBinder {
            ty: Self::unnamed(&binder.ty),
            ..binder
        }
    }

    fn record_locals(&mut self, plan: &EmitPlan, value: &TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(lambda) => self.record_block(plan, &lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.record_block(plan, block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.record_match(plan, matched)
            }
            _ => (value.children().into_iter()).for_each(|child| self.record_locals(plan, child)),
        }
    }

    fn record_block(&mut self, plan: &EmitPlan, block: &TypedBlock) {
        for item in &block.items {
            self.record_locals(plan, item.expr());
            if let TypedBodyItem::Let(binder, value) = item
                && self.are_held_by(plan, value)
            {
                self.locals.insert(binder.binding);
            }
        }
    }

    fn record_match(&mut self, plan: &EmitPlan, matched: &TypedMatch) {
        self.record_locals(plan, &matched.value);
        let taken_out = self.are_taken_out_of(plan, &matched.value);
        for arm in &matched.arms {
            if taken_out {
                let binders = arm.pattern.binders().into_iter();
                self.locals.extend(binders.map(|binder| binder.binding));
            }
            self.record_block(plan, &arm.body);
        }
    }

    fn are_held_by(&self, plan: &EmitPlan, value: &TypedExpr) -> bool {
        value.ty.holds_function()
            && (ReturnedValues::new(self.program).of_value(value))
                .into_iter()
                .any(|chosen| self.are_held_by_chosen(plan, chosen))
    }

    fn are_held_by_chosen(&self, plan: &EmitPlan, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Fn(_) => Subtree::first_capture(value).is_some(),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.is_unnamed(*local),
            TypedExprKind::Call(callee, arguments) => {
                Self::returns_unnamed(plan, callee) || self.are_passed_in(plan, arguments)
            }
            TypedExprKind::Variant(_, payloads, _) => self.are_any_held(plan, payloads.iter()),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.are_any_held(plan, fields.iter().map(|(_, field)| field))
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                self.are_taken_out_of(plan, owner)
            }
            _ => false,
        }
    }

    fn are_taken_out_of(&self, plan: &EmitPlan, holder: &TypedExpr) -> bool {
        holder.ty.holds_function()
            && (self.are_held_by(plan, holder) || Self::writes_closure(holder))
    }

    fn writes_closure(holder: &TypedExpr) -> bool {
        (Subtree::of(holder).into_iter()).any(|part| matches!(part.kind, TypedExprKind::Fn(_)))
    }

    fn is_unnamed(&self, local: BindingId) -> bool {
        self.locals.contains(&local) || self.is_parameter(local)
    }

    fn is_parameter(&self, local: BindingId) -> bool {
        (self.program.ownership.parameter_modes)
            .mode(local)
            .is_some()
    }

    fn returns_unnamed(plan: &EmitPlan, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &callee.kind else {
            return false;
        };
        (plan.definition(*function)).is_some_and(|definition| match &definition.scheme.body {
            Type::Function(_, _, result) => result.holds_function(),
            _ => false,
        })
    }

    fn are_passed_in(&self, plan: &EmitPlan, arguments: &[TypedArgument]) -> bool {
        self.are_any_held(plan, arguments.iter().map(|argument| &argument.value))
    }

    fn are_any_held<'e>(
        &self,
        plan: &EmitPlan,
        mut values: impl Iterator<Item = &'e TypedExpr>,
    ) -> bool {
        values.any(|value| self.are_held_by(plan, value))
    }

    fn unnamed(ty: &Type) -> Type {
        match ty {
            Type::Function(..) => Type::Var(TypeVar::new(0)),
            Type::Named(name, parts) => {
                Type::Named(*name, parts.iter().map(Self::unnamed).collect())
            }
            _ => ty.clone(),
        }
    }
}
