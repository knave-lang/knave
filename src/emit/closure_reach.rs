use super::function_values::FunctionValues;
use super::plan::EmitPlan;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLeaf,
    TypedMatch, TypedStructExpr,
};

pub(super) struct ClosureReach<'a> {
    values: FunctionValues<'a>,
}

impl<'a> ClosureReach<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>) -> Self {
        Self {
            values: FunctionValues::new(plan),
        }
    }

    pub(super) fn misses(&self, local: BindingId, items: &[TypedBodyItem]) -> bool {
        (items.iter()).all(|item| self.is_only_read(local, item.expr()))
    }

    pub(super) fn misses_the_parts_of(&self, matched: &TypedMatch) -> bool {
        (matched.arms.iter()).all(|arm| {
            (arm.pattern.binders().iter())
                .filter(|binder| binder.ty.holds_function())
                .all(|binder| self.misses(binder.binding, &arm.body.items))
        })
    }

    fn is_only_read(&self, local: BindingId, expr: &TypedExpr) -> bool {
        if Self::is_place_in(local, expr) {
            return false;
        }
        if let Some(call) = PassedCall::of(expr) {
            return self.is_only_read_by(local, expr, &call);
        }
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Match(matched))
                if Self::is_place_in(local, &matched.value) =>
            {
                self.misses_the_parts_of(matched)
                    && (matched.arms.iter()).all(|arm| self.misses(local, &arm.body.items))
            }
            _ => (expr.children().into_iter()).all(|child| self.is_only_read(local, child)),
        }
    }

    fn is_only_read_by(&self, local: BindingId, expr: &TypedExpr, call: &PassedCall) -> bool {
        let is_passed = |argument: &TypedArgument| Self::is_place_in(local, &argument.value);
        let reads_callee =
            Self::is_place_in(local, call.callee) || self.is_only_read(local, call.callee);
        let reads_others = (call.arguments.iter())
            .filter(|argument| !is_passed(argument))
            .all(|argument| self.is_only_read(local, &argument.value));
        let position = call.arguments.iter().position(is_passed);
        reads_callee
            && reads_others
            && position.is_none_or(|position| self.keeps_apart(expr, call, position))
    }

    fn keeps_apart(&self, expr: &TypedExpr, call: &PassedCall, position: usize) -> bool {
        let (earlier, later) = call.arguments.split_at(position);
        !expr.ty.holds_function()
            && !(earlier.iter()).any(|argument| argument.value.ty.holds_function())
            && !(later.iter().skip(1))
                .any(|argument| self.values.may_hold_a_closure(&argument.value))
    }

    fn is_place_in(local: BindingId, place: &TypedExpr) -> bool {
        match &place.kind {
            TypedExprKind::Borrow(_, inner)
            | TypedExprKind::Struct(TypedStructExpr::Field(inner, _)) => {
                Self::is_place_in(local, inner)
            }
            TypedExprKind::Leaf(TypedLeaf::Local(named)) => *named == local,
            _ => false,
        }
    }
}
