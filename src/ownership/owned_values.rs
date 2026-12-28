use super::dropped_value::DroppedValue;
use super::parameter_owner::ParameterOwner;
use crate::core::BindingId;
use crate::types::{
    DeclaredTypes, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedMatch,
};

#[derive(Clone, Copy)]
pub(super) struct OwnedValues<'e> {
    lambda: &'e TypedLambda,
    owner: ParameterOwner,
}

struct OwnedValue<'e> {
    binder: &'e TypedBinder,
    dropped: DroppedValue,
}

impl<'e> OwnedValues<'e> {
    pub fn new(lambda: &'e TypedLambda, owner: ParameterOwner) -> Self {
        Self { lambda, owner }
    }

    pub fn of(&self, binding: BindingId) -> Option<DroppedValue> {
        Some(self.owned_by(binding)?.dropped)
    }

    pub fn unless_held_as_view(
        &self,
        binding: BindingId,
        declared: &DeclaredTypes<'_>,
    ) -> Option<DroppedValue> {
        self.owned_by(binding)
            .filter(|owned| !declared.is_held_as_view(&owned.binder.ty))
            .map(|owned| owned.dropped)
    }

    fn owned_by(&self, binding: BindingId) -> Option<OwnedValue<'e>> {
        match self
            .lambda
            .params
            .iter()
            .find(|parameter| parameter.binding == binding)
        {
            Some(parameter) if parameter.ty.is_reference() => None,
            Some(parameter) => Some(OwnedValue {
                binder: parameter,
                dropped: self.owner.dropped_parameter(parameter.span),
            }),
            None => self.owned_local(binding),
        }
    }

    fn owned_local(&self, binding: BindingId) -> Option<OwnedValue<'e>> {
        let binder = Self::owned_binder_in(&self.lambda.body, binding)?;
        let dropped = if self.outlives_every_block(binding) {
            DroppedValue::Local(binder.span)
        } else {
            DroppedValue::BlockLocal(binder.span)
        };
        Some(OwnedValue { binder, dropped })
    }

    fn outlives_every_block(&self, binding: BindingId) -> bool {
        self.owner.keeps_body_locals_until_return() && self.binds_in_body(binding)
    }

    fn binds_in_body(&self, binding: BindingId) -> bool {
        self.lambda
            .body
            .items
            .iter()
            .any(|item| matches!(item, TypedBodyItem::Let(binder, _) if binder.binding == binding))
    }

    fn owned_binder_in(block: &'e TypedBlock, binding: BindingId) -> Option<&'e TypedBinder> {
        block.items.iter().find_map(|item| match item {
            TypedBodyItem::Let(binder, _) if binder.binding == binding => Some(binder),
            TypedBodyItem::Let(_, value) | TypedBodyItem::Expr(value) => {
                Self::owned_binder_inside(value, binding)
            }
        })
    }

    fn owned_binder_inside(expr: &'e TypedExpr, binding: BindingId) -> Option<&'e TypedBinder> {
        match &expr.kind {
            TypedExprKind::Fn(_) => None,
            TypedExprKind::Call(callee, arguments)
                if let Some(repeated) = TypedLambda::inlinable_literal(callee) =>
            {
                Self::owned_loop_binder(repeated, binding).or_else(|| {
                    (arguments.iter())
                        .find_map(|argument| Self::owned_binder_inside(&argument.value, binding))
                })
            }
            TypedExprKind::Control(TypedControl::Block(block)) => {
                Self::owned_binder_in(block, binding)
            }
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                Self::owned_arm_binder(matched, binding)
            }
            _ => expr
                .children()
                .into_iter()
                .find_map(|child| Self::owned_binder_inside(child, binding)),
        }
    }

    fn owned_loop_binder(repeated: &'e TypedLambda, binding: BindingId) -> Option<&'e TypedBinder> {
        (repeated.params.iter())
            .find(|parameter| parameter.binding == binding && !parameter.ty.is_reference())
            .or_else(|| Self::owned_binder_in(&repeated.body, binding))
    }

    fn owned_arm_binder(matched: &'e TypedMatch, binding: BindingId) -> Option<&'e TypedBinder> {
        let owns_its_value = !matched.value.ty.is_reference();
        matched
            .arms
            .iter()
            .find_map(|arm| {
                let bound = arm
                    .pattern
                    .binders()
                    .into_iter()
                    .find(|binder| binder.binding == binding);
                match bound {
                    Some(binder) => owns_its_value.then_some(binder),
                    None => Self::owned_binder_in(&arm.body, binding),
                }
            })
            .or_else(|| Self::owned_binder_inside(&matched.value, binding))
    }
}
