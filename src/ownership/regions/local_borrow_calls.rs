use rustc_hash::FxHashSet;

use super::callee_parameters::CalleeParameters;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl,
    TypedExpr, TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedProgram,
};

pub(super) struct BorrowPassingCall<'a> {
    pub callee: BindingId,
    pub arguments: &'a [TypedArgument],
}

pub(super) struct LocalBorrowCalls<'a> {
    program: &'a TypedProgram,
    outliving: FxHashSet<BindingId>,
    pub callees: FxHashSet<BindingId>,
    pub borrow_passing_calls: Vec<BorrowPassingCall<'a>>,
}

impl<'a> LocalBorrowCalls<'a> {
    pub(super) fn of(program: &'a TypedProgram, lambda: &'a TypedLambda) -> Self {
        let outliving = lambda
            .params
            .iter()
            .filter(|param| program.type_holds_borrow(&param.ty))
            .map(|param| param.binding)
            .collect();
        let mut calls = Self {
            program,
            outliving,
            callees: FxHashSet::default(),
            borrow_passing_calls: Vec::new(),
        };
        calls.block(&lambda.body);
        calls
    }

    fn block(&mut self, block: &'a TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &'a TypedExpr) {
        self.expr(value);
        if self.program.type_holds_borrow(&binder.ty) && self.outlives_body(value) {
            self.outliving.insert(binder.binding);
        }
    }

    fn expr(&mut self, expr: &'a TypedExpr) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            self.call(callee, arguments);
        }
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.expr(child)),
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &'a [TypedArgument]) {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding))
                if !self.arguments_outlive_body(arguments) =>
            {
                self.callees.insert(binding);
            }
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => self.pass(binding, arguments),
            _ => {}
        }
    }

    fn pass(&mut self, callee: BindingId, arguments: &'a [TypedArgument]) {
        if arguments
            .iter()
            .any(|argument| self.borrow_returning_local(argument).is_some())
        {
            self.borrow_passing_calls
                .push(BorrowPassingCall { callee, arguments });
        }
    }

    fn matched(&mut self, matched: &'a TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn arguments_outlive_body(&self, arguments: &[TypedArgument]) -> bool {
        arguments
            .iter()
            .all(|argument| self.argument_outlives_body(argument))
    }

    fn argument_outlives_body(&self, argument: &TypedArgument) -> bool {
        if self.program.type_holds_borrow(&argument.value.ty) {
            self.outlives_body(&argument.value)
        } else {
            argument.borrow == Borrow::None
        }
    }

    fn outlives_body(&self, expr: &TypedExpr) -> bool {
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Literal(_) | TypedLeaf::Global(_, _)) => true,
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.outliving.contains(binding),
            _ if let Some(PassedCall { arguments, .. }) = PassedCall::of(expr) => {
                self.arguments_outlive_body(arguments)
            }
            TypedExprKind::Control(control) => self.control_outlives_body(control),
            _ => false,
        }
    }

    fn control_outlives_body(&self, control: &TypedControl) -> bool {
        match control {
            TypedControl::If(_, then, otherwise) => {
                self.outlives_body(then) && self.outlives_body(otherwise)
            }
            TypedControl::Match(matched) => matched
                .arms
                .iter()
                .all(|arm| self.block_outlives_body(&arm.body)),
            TypedControl::Block(block) => self.block_outlives_body(block),
        }
    }

    fn block_outlives_body(&self, block: &TypedBlock) -> bool {
        matches!(block.items.last(), Some(TypedBodyItem::Expr(tail)) if self.outlives_body(tail))
    }

    pub(super) fn higher_ranked_locals(
        &self,
        call: &BorrowPassingCall<'a>,
        parameters: &CalleeParameters,
    ) -> impl Iterator<Item = BindingId> {
        parameters
            .matched(call.arguments)
            .filter(|matched| matched.higher_ranked)
            .filter_map(|matched| self.borrow_returning_local(matched.argument))
    }

    fn borrow_returning_local(&self, argument: &TypedArgument) -> Option<BindingId> {
        match argument.value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local))
                if self
                    .program
                    .is_function_returning_borrow(&argument.value.ty) =>
            {
                Some(local)
            }
            _ => None,
        }
    }
}
