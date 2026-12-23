use super::struct_borrows::StructBorrows;
use crate::types::{
    Borrow, PassedCall, StoredLenders, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda, TypedMatch, TypedProgram,
};

pub(super) struct StructBorrowWalk<'a> {
    borrows: StructBorrows<'a>,
    stores_borrow: bool,
}

impl<'a> StructBorrowWalk<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        lenders: &'a StoredLenders,
        parameter: &TypedBinder,
    ) -> Self {
        Self {
            borrows: StructBorrows::new(program, lenders, parameter.binding),
            stores_borrow: false,
        }
    }

    pub(super) fn leaves(mut self, body: &TypedBlock) -> bool {
        self.block(body);
        self.stores_borrow || self.borrows.block(body)
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item {
                self.borrows.bind(binder, value);
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(closure) => self.closure(closure),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Recur(arguments) => {
                self.arguments(arguments);
                self.stores_borrow |= arguments
                    .iter()
                    .any(|argument| self.borrows.passed(argument));
            }
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.call(callee, arguments);
            }
            _ => (expr.children().into_iter()).for_each(|child| self.expr(child)),
        }
    }

    fn closure(&mut self, closure: &TypedLambda) {
        for parameter in &closure.params {
            self.borrows.hold(parameter);
        }
        self.block(&closure.body);
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        let lent = self.borrows.matched(&matched.value);
        for arm in &matched.arms {
            if lent {
                for binder in arm.pattern.binders() {
                    self.borrows.hold(binder);
                }
            }
            self.block(&arm.body);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        self.arguments(arguments);
        self.stores_borrow |= self.stores_in_an_argument(arguments);
        match &callee.kind {
            TypedExprKind::Fn(repeated) => self.repeated(repeated, arguments),
            _ => self.expr(callee),
        }
    }

    fn repeated(&mut self, repeated: &TypedLambda, arguments: &[TypedArgument]) {
        for (parameter, argument) in repeated.params.iter().zip(arguments) {
            if self.borrows.passed(argument) {
                self.borrows.hold(parameter);
            }
        }
        self.block(&repeated.body);
    }

    fn arguments(&mut self, arguments: &[TypedArgument]) {
        for argument in arguments {
            self.expr(&argument.value);
        }
    }

    fn stores_in_an_argument(&self, arguments: &[TypedArgument]) -> bool {
        (arguments.iter().enumerate())
            .filter(|(_, target)| self.may_receive(target))
            .any(|(position, _)| {
                (arguments.iter().enumerate())
                    .any(|(other, stored)| other != position && self.borrows.passed(stored))
            })
    }

    fn may_receive(&self, target: &TypedArgument) -> bool {
        let is_changed =
            target.borrow == Borrow::Mutable || matches!(target.value.ty, Type::Mut(..));
        is_changed && self.borrows.may_carry(target.value.ty.referent())
    }
}
