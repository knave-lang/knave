use rustc_hash::FxHashMap;

use super::argument_lenders::{ArgumentLenders, Lenders};
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch, TypedProgram,
};

pub(super) struct PassedFunction {
    pub callee: BindingId,
    pub position: usize,
}

pub(super) struct FunctionUses {
    pub function: BindingId,
    pub lenders: Option<Lenders>,
    pub passes: Vec<PassedFunction>,
}

impl FunctionUses {
    fn new(function: BindingId) -> Self {
        Self {
            function,
            lenders: Some(Lenders::default()),
            passes: Vec::new(),
        }
    }

    pub(super) fn keep_lenders(&mut self, may_share: impl FnOnce(&Lenders) -> bool) {
        self.lenders = self.lenders.take().filter(may_share);
    }

    fn lend(&mut self, lenders: Option<Lenders>) {
        self.lenders = self.lenders.take().zip(lenders).map(|(mut known, added)| {
            known.extend(added);
            known
        });
    }
}

pub(super) struct FunctionUseSearch<'a> {
    lenders: ArgumentLenders<'a>,
    uses: Vec<FunctionUses>,
    positions: FxHashMap<BindingId, usize>,
}

impl<'a> FunctionUseSearch<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        lambda: &TypedLambda,
        functions: &[&TypedBinder],
    ) -> Vec<FunctionUses> {
        let mut search = Self {
            lenders: ArgumentLenders::of_parameters(program, lambda),
            uses: (functions.iter())
                .map(|function| FunctionUses::new(function.binding))
                .collect(),
            positions: (functions.iter().enumerate())
                .map(|(position, function)| (function.binding, position))
                .collect(),
        };
        search.block(&lambda.body);
        search.uses
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(binder, value) => self.binding(binder, value),
                TypedBodyItem::Expr(expr) => self.expr(expr),
            }
        }
    }

    fn binding(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if let Some(position) = self.position(value) {
            self.positions.insert(binder.binding, position);
        } else {
            self.expr(value);
            self.lenders.bind(binder, value);
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            self.call(callee, arguments);
            return;
        }
        match &expr.kind {
            TypedExprKind::Leaf(_) => self.keep(expr),
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.expr(child)),
        }
    }

    fn keep(&mut self, leaf: &TypedExpr) {
        if let Some(position) = self.position(leaf) {
            self.uses[position].lend(None);
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        if let Some(position) = self.position(callee) {
            self.lend_arguments(position, arguments);
        } else {
            self.expr(callee);
        }
        for (position, argument) in arguments.iter().enumerate() {
            match (&callee.kind, self.position(&argument.value)) {
                (TypedExprKind::Leaf(TypedLeaf::Global(callee, _)), Some(function)) => {
                    self.lend_arguments(function, arguments);
                    self.uses[function].passes.push(PassedFunction {
                        callee: *callee,
                        position,
                    });
                }
                _ => self.expr(&argument.value),
            }
        }
    }

    fn lend_arguments(&mut self, function: usize, arguments: &[TypedArgument]) {
        let lenders = self.lenders.of_arguments(arguments);
        self.uses[function].lend(lenders);
    }

    fn position(&self, expr: &TypedExpr) -> Option<usize> {
        match expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => self.positions.get(&local).copied(),
            _ => None,
        }
    }
}
