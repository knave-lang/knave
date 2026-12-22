use super::let_values::LetValues;
use super::returned_borrows::ReturnedBorrows;
use crate::core::BindingId;
use crate::ownership::loans::{BodyWalk, HeldValue, LoanRules};
use crate::types::{
    Type, TypedBlock, TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedProgram,
};

pub struct ClosureResults<'w> {
    program: &'w TypedProgram,
    rules: &'w LoanRules<'w>,
    lets: &'w LetValues<'w>,
}

impl<'w> ClosureResults<'w> {
    pub fn new(
        program: &'w TypedProgram,
        rules: &'w LoanRules<'w>,
        lets: &'w LetValues<'w>,
    ) -> Self {
        Self {
            program,
            rules,
            lets,
        }
    }

    pub fn returned(&self, closure: &'w TypedExpr) -> ReturnedBorrows<'w> {
        match &closure.kind {
            TypedExprKind::Fn(lambda) => self.returned_by(lambda),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.returned_by_local(*binding, &closure.ty)
            }
            TypedExprKind::Control(control) => Self::tails(control)
                .into_iter()
                .map(|tail| self.returned(tail))
                .fold(ReturnedBorrows::default(), ReturnedBorrows::merged),
            _ => ReturnedBorrows::default(),
        }
    }

    fn returned_by(&self, lambda: &'w TypedLambda) -> ReturnedBorrows<'w> {
        let returned = ReturnedBorrows::from(BodyWalk::new(self.rules).walk(lambda));
        match lambda.body.tail() {
            Some(tail) => returned.merged(self.returned_by_called_closure(tail)),
            None => returned,
        }
    }

    fn returned_by_called_closure(&self, tail: &'w TypedExpr) -> ReturnedBorrows<'w> {
        let returned = match &tail.kind {
            TypedExprKind::Call(callee, _) => self.returned(callee),
            TypedExprKind::Control(control) => Self::tails(control)
                .into_iter()
                .map(|tail| self.returned_by_called_closure(tail))
                .fold(ReturnedBorrows::default(), ReturnedBorrows::merged),
            _ => ReturnedBorrows::default(),
        };
        returned.beneath(self.rules.ties().layers_coerced_away(tail))
    }

    fn returned_by_local(&self, binding: BindingId, ty: &Type) -> ReturnedBorrows<'w> {
        match self.lets.value(binding) {
            Some(value) => self.returned(value),
            None if self.program.type_holds_borrow(ty) => {
                ReturnedBorrows::from(HeldValue::of(binding))
            }
            None => ReturnedBorrows::default(),
        }
    }

    fn tails(control: &'w TypedControl) -> Vec<&'w TypedExpr> {
        match control {
            TypedControl::Block(block) => block.tail().into_iter().collect(),
            TypedControl::If(_, then, otherwise) => vec![then, otherwise],
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .map(|arm| &arm.body)
                .filter_map(TypedBlock::tail)
                .collect(),
        }
    }
}
