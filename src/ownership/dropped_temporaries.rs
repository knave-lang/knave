use super::dropped_value::DroppedValue;
use super::promoted_constants::PromotedConstants;
use crate::core::BindingId;
use crate::types::{
    TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedStructExpr,
};

#[derive(Clone)]
pub(super) struct DroppedTemporaries<'e> {
    enclosing_functions: Vec<&'e TypedLambda>,
    constants: PromotedConstants<'e>,
    taker: TemporaryTaker,
}

#[derive(Clone, Copy)]
enum TemporaryTaker {
    Function,
    Closure,
}

impl<'e> DroppedTemporaries<'e> {
    pub(super) fn new(
        enclosing_functions: Vec<&'e TypedLambda>,
        constants: PromotedConstants<'e>,
    ) -> Self {
        Self {
            enclosing_functions,
            constants,
            taker: TemporaryTaker::Function,
        }
    }

    pub(super) fn taken_by_a_closure(&self) -> Self {
        Self {
            taker: TemporaryTaker::Closure,
            ..self.clone()
        }
    }

    pub(super) fn lent_to_a_call(&self, lent: &TypedExpr) -> Option<DroppedValue> {
        if self.yields_borrowed_parameter(lent) {
            return None;
        }
        self.borrowed(lent)
    }

    pub(super) fn borrowed(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        match self.taker {
            TemporaryTaker::Function => self.borrowed_by_a_function(borrowed),
            TemporaryTaker::Closure => self.constants.dropped_computed_temporary(borrowed),
        }
    }

    fn borrowed_by_a_function(&self, borrowed: &TypedExpr) -> Option<DroppedValue> {
        match &borrowed.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _))
                if owner.ty.is_reference() || borrowed.ty.is_held_as_view() =>
            {
                None
            }
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.lent_to_a_call(owner),
            _ => self.constants.dropped_temporary(borrowed),
        }
    }

    fn yields_borrowed_parameter(&self, value: &TypedExpr) -> bool {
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
                self.yields_borrowed_parameter(then) && self.yields_borrowed_parameter(otherwise)
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .all(|arm| self.block_yields_borrowed_parameter(&arm.body)),
        }
    }

    fn block_yields_borrowed_parameter(&self, block: &TypedBlock) -> bool {
        block
            .tail()
            .is_some_and(|tail| self.yields_borrowed_parameter(tail))
    }
}
