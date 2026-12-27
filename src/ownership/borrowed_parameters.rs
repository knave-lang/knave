use crate::core::BindingId;
use crate::types::{TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) struct BorrowedParameters<'e> {
    enclosing_functions: Vec<&'e TypedLambda>,
}

impl<'e> BorrowedParameters<'e> {
    pub(super) fn new(enclosing_functions: Vec<&'e TypedLambda>) -> Self {
        Self {
            enclosing_functions,
        }
    }

    pub(super) fn are_yielded_by(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.borrows_parameter(*binding),
            TypedExprKind::Control(control) => self.branches_yield_borrowed_parameter(control),
            _ => false,
        }
    }

    fn borrows_parameter(&self, binding: BindingId) -> bool {
        self.enclosing_functions
            .iter()
            .flat_map(|function| &function.params)
            .any(|parameter| parameter.binding == binding && parameter.ty.is_reference())
    }

    fn branches_yield_borrowed_parameter(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::Block(block) => self.block_yields_borrowed_parameter(block),
            TypedControl::If(_, then, otherwise) => {
                self.are_yielded_by(then) && self.are_yielded_by(otherwise)
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .all(|arm| self.block_yields_borrowed_parameter(&arm.body)),
        }
    }

    fn block_yields_borrowed_parameter(&self, block: &TypedBlock) -> bool {
        block.tail().is_some_and(|tail| self.are_yielded_by(tail))
    }
}
