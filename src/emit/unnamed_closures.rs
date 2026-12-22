use rustc_hash::FxHashSet;

use super::plan::EmitPlan;
use super::stored_functions::StoredFunctions;
use crate::core::BindingId;
use crate::ownership::Subtree;
use crate::types::{
    ReturnedValues, Type, TypeVar, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram, TypedStructExpr,
};

pub(super) struct UnnamedClosures<'a> {
    program: &'a TypedProgram,
    locals: FxHashSet<BindingId>,
}

impl<'a> UnnamedClosures<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            program,
            locals: FxHashSet::default(),
        }
    }

    pub(super) fn annotated(
        &mut self,
        plan: &EmitPlan,
        binder: TypedBinder,
        value: &TypedExpr,
    ) -> TypedBinder {
        if !self.are_held_by(plan, value) {
            return binder;
        }
        self.locals.insert(binder.binding);
        TypedBinder {
            ty: Self::unnamed(&binder.ty),
            ..binder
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
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.is_unnamed(*local, &value.ty),
            TypedExprKind::Call(callee, arguments) => {
                Self::returns_unnamed(plan, callee) || self.are_passed_in(plan, arguments)
            }
            TypedExprKind::Variant(_, payloads, _) => self.are_any_held(plan, payloads.iter()),
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.are_any_held(plan, fields.iter().map(|(_, field)| field))
            }
            _ => false,
        }
    }

    fn is_unnamed(&self, local: BindingId, ty: &Type) -> bool {
        self.locals.contains(&local) || self.is_function_parameter(local, ty)
    }

    fn is_function_parameter(&self, local: BindingId, ty: &Type) -> bool {
        matches!(ty, Type::Function(..))
            && self.program.ownership.parameter_modes.mode(local).is_some()
            && !StoredFunctions::new(self.program).stores(local)
    }

    fn returns_unnamed(plan: &EmitPlan, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function)) = &callee.kind else {
            return false;
        };
        (plan.definition(*function))
            .filter(|definition| definition.value.lambda_value().is_some())
            .is_some_and(|definition| match &definition.scheme.body {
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
