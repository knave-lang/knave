use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, Type, TypedBodyItem, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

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
        (self.plan.definition(*function)).is_none_or(|definition| {
            !matches!(&definition.scheme.body, Type::Function(_, _, result) if !result.holds_function())
        })
    }

    pub(super) fn are_stored_in(holder: BindingId, items: &[TypedBodyItem]) -> bool {
        (items.iter()).any(|item| Self::store_in(holder, item.expr()))
    }

    fn store_in(holder: BindingId, expr: &TypedExpr) -> bool {
        PassedCall::of(expr).is_some_and(|call| Self::are_stored_by(expr, &call, holder))
            || (expr.children().into_iter()).any(|child| Self::store_in(holder, child))
    }

    fn are_stored_by(expr: &TypedExpr, call: &PassedCall, holder: BindingId) -> bool {
        let Some((place, stored)) = call.arguments.split_first() else {
            return false;
        };
        let changes = matches!(expr.kind, TypedExprKind::Assign(_))
            || matches!(place.borrow, Borrow::Mutable)
            || matches!(place.value.kind, TypedExprKind::Borrow(..));
        changes
            && Self::is_local(holder, &place.value)
            && (stored.iter()).any(|each| Self::may_be_a_closure(&each.value))
    }

    fn is_local(local: BindingId, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Borrow(_, borrowed) => Self::is_local(local, borrowed),
            TypedExprKind::Leaf(TypedLeaf::Local(named)) => *named == local,
            _ => false,
        }
    }

    fn may_be_a_closure(value: &TypedExpr) -> bool {
        value.ty.holds_function()
            && match &value.kind {
                TypedExprKind::Leaf(leaf) => matches!(leaf, TypedLeaf::Local(_)),
                TypedExprKind::Fn(_) => true,
                _ => (value.children().into_iter()).any(Self::may_be_a_closure),
            }
    }
}
