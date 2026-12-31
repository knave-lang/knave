use super::plan::EmitPlan;
use crate::types::{PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) struct FunctionValues<'a> {
    plan: &'a EmitPlan<'a>,
}

impl<'a> FunctionValues<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self { plan }
    }

    pub(super) fn arise_in(&self, function: &TypedLambda) -> bool {
        (function.params.iter()).any(|param| param.ty.holds_function())
            || (function.body.items.iter()).any(|item| self.arise_from(item.expr()))
    }

    fn arise_from(&self, expr: &TypedExpr) -> bool {
        let Some(call) = PassedCall::of(expr) else {
            return self.is_a_function(expr)
                || (expr.children().into_iter()).any(|child| self.arise_from(child));
        };
        (expr.ty.holds_function() && self.returns_its_own_function(call.callee))
            || (call.callee.children().into_iter()).any(|child| self.arise_from(child))
            || (call.arguments.iter()).any(|argument| self.arise_from(&argument.value))
    }

    fn is_a_function(&self, expr: &TypedExpr) -> bool {
        matches!(
            expr.kind,
            TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Global(..) | TypedLeaf::Rust(_))
        ) && expr.ty.holds_function()
    }

    fn returns_its_own_function(&self, callee: &TypedExpr) -> bool {
        let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = &callee.kind else {
            return true;
        };
        (self.plan.definitions().definition(*function)).is_none_or(|definition| {
            !matches!(&definition.scheme.body, Type::Function(_, _, result) if !result.holds_function())
        })
    }

    pub(super) fn may_hold_a_closure(&self, value: &TypedExpr) -> bool {
        if !value.ty.holds_function() {
            return false;
        }
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(..)) => false,
            TypedExprKind::Leaf(_) | TypedExprKind::Fn(_) => true,
            _ if let Some(call) = PassedCall::of(value) => {
                self.returns_its_own_function(call.callee)
                    || (call.arguments.iter()).any(|each| self.may_hold_a_closure(&each.value))
            }
            _ => (value.children().into_iter()).any(|child| self.may_hold_a_closure(child)),
        }
    }
}
