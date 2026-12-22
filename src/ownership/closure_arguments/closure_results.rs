use super::let_values::LetValues;
use crate::core::BindingId;
use crate::ownership::loans::{BodyWalk, BorrowOrigin, HeldValue, LoanRules};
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

    pub fn origins(&self, closure: &'w TypedExpr) -> Vec<BorrowOrigin> {
        match &closure.kind {
            TypedExprKind::Fn(lambda) => self.returned_by(lambda),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                self.returned_by_local(*binding, &closure.ty)
            }
            TypedExprKind::Control(control) => Self::tails(control)
                .into_iter()
                .flat_map(|tail| self.origins(tail))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn returned_by(&self, lambda: &'w TypedLambda) -> Vec<BorrowOrigin> {
        let mut origins = BodyWalk::new(self.rules).walk(lambda).origins().of_result();
        if let Some(tail) = lambda.body.tail() {
            origins.extend(self.returned_by_called_closure(tail));
        }
        origins
    }

    fn returned_by_called_closure(&self, tail: &'w TypedExpr) -> Vec<BorrowOrigin> {
        match &tail.kind {
            TypedExprKind::Call(callee, _) => self.origins(callee),
            TypedExprKind::Control(control) => Self::tails(control)
                .into_iter()
                .flat_map(|tail| self.returned_by_called_closure(tail))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn returned_by_local(&self, binding: BindingId, ty: &Type) -> Vec<BorrowOrigin> {
        match self.lets.value(binding) {
            Some(value) => self.origins(value),
            None if self.program.type_holds_borrow(ty) => {
                vec![BorrowOrigin::Held(HeldValue::of(binding))]
            }
            None => Vec::new(),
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
