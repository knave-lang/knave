use crate::core::BindingId;
use crate::types::{
    TypedBinder, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
};

#[derive(Clone, Copy)]
pub(super) struct YieldedParameters<'e> {
    lambda: &'e TypedLambda,
}

impl<'e> YieldedParameters<'e> {
    pub(super) fn new(lambda: &'e TypedLambda) -> Self {
        Self { lambda }
    }

    pub(super) fn parameter(&self, binding: BindingId) -> Option<&'e TypedBinder> {
        self.lambda
            .params
            .iter()
            .find(|parameter| parameter.binding == binding)
    }

    pub(super) fn are_borrowed_in(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self
                .parameter(*binding)
                .is_some_and(|parameter| parameter.ty.is_reference()),
            TypedExprKind::Control(control) => self.are_borrowed_in_branches(control),
            _ => false,
        }
    }

    fn are_borrowed_in_branches(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.are_borrowed_in_block(block),
            TypedControl::If(_, then, otherwise) => {
                self.are_borrowed_in(then) && self.are_borrowed_in(otherwise)
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .all(|arm| self.are_borrowed_in_block(&arm.body)),
        }
    }

    fn are_borrowed_in_block(&self, block: &TypedBlock) -> bool {
        block.tail().is_some_and(|tail| self.are_borrowed_in(tail))
    }
}
