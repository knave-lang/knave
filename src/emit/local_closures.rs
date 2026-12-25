use rustc_hash::{FxHashMap, FxHashSet};

use super::function_borrow::FunctionBorrow;
use super::plan::EmitPlan;
use super::unnamed_closures::UnnamedClosures;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBinder, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedProgram,
};

pub struct LocalClosures<'a> {
    program: &'a TypedProgram,
    argument_borrows: FxHashMap<BindingId, Vec<Option<FunctionBorrow>>>,
    borrowed_parameters: FxHashMap<BindingId, FunctionBorrow>,
    mutably_borrowed_arguments: FxHashSet<BindingId>,
    unnamed: UnnamedClosures<'a>,
}

impl<'a> LocalClosures<'a> {
    pub fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            argument_borrows: FxHashMap::default(),
            borrowed_parameters: FxHashMap::default(),
            mutably_borrowed_arguments: FxHashSet::default(),
            unnamed: UnnamedClosures::new(program, plan),
        }
    }

    pub fn of(program: &'a TypedProgram, plan: &'a EmitPlan<'a>, value: &'a TypedExpr) -> Self {
        let mut found = Self {
            unnamed: UnnamedClosures::new(program, plan).within(value),
            ..Self::new(program, plan)
        };
        if !program.ownership.lambdas.borrowing.is_empty() {
            found.find_closures(value);
        }
        found
    }

    fn find_closures(&mut self, value: &TypedExpr) {
        value
            .let_bindings()
            .for_each(|(binder, value)| self.register(binder, value));
        if !self.argument_borrows.is_empty() {
            self.expr(value);
        }
    }

    pub(super) fn annotated(&mut self, binder: &TypedBinder, value: &TypedExpr) -> TypedBinder {
        self.unnamed.annotated(binder, value)
    }

    pub fn borrows_arguments_of(&self, closure: BindingId) -> bool {
        self.argument_borrows.contains_key(&closure)
    }

    pub fn parameter_borrow(&self, parameter: BindingId) -> Option<FunctionBorrow> {
        self.borrowed_parameters.get(&parameter).copied()
    }

    pub fn argument_borrow(
        &self,
        callee: &TypedExpr,
        position: usize,
        argument: &TypedExpr,
    ) -> Option<FunctionBorrow> {
        let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = callee.kind else {
            return None;
        };
        if self.is_borrowed_parameter(argument) {
            return None;
        }
        self.argument_borrows
            .get(&closure)?
            .get(position)
            .copied()
            .flatten()
    }

    pub fn mutably_borrowed_arguments(&self) -> impl Iterator<Item = BindingId> + '_ {
        self.mutably_borrowed_arguments.iter().copied()
    }

    fn is_borrowed_parameter(&self, argument: &TypedExpr) -> bool {
        matches!(argument.kind, TypedExprKind::Leaf(TypedLeaf::Local(local))
            if self.borrowed_parameters.contains_key(&local))
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.call(callee, arguments)
            }
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.expr(child)),
        }
    }

    fn register(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        let Some(lambda) = value.lambda_value() else {
            return;
        };
        if let Some(borrowed) = self
            .program
            .ownership
            .lambdas
            .borrowing
            .get(&binder.binding)
        {
            self.register_closure(binder.binding, lambda, borrowed);
        }
    }

    fn register_closure(
        &mut self,
        closure: BindingId,
        lambda: &TypedLambda,
        borrowed: &FxHashSet<BindingId>,
    ) {
        let borrows: Vec<Option<FunctionBorrow>> = lambda
            .params
            .iter()
            .map(|param| Self::function_borrow(param, borrowed))
            .collect();
        let parameter_borrows = lambda
            .params
            .iter()
            .zip(&borrows)
            .filter_map(|(param, borrow)| borrow.map(|borrow| (param.binding, borrow)));
        self.borrowed_parameters.extend(parameter_borrows);
        self.argument_borrows.insert(closure, borrows);
    }

    fn function_borrow(
        param: &TypedBinder,
        borrowed: &FxHashSet<BindingId>,
    ) -> Option<FunctionBorrow> {
        let Type::Function(kind, _, _) = param.ty else {
            return None;
        };
        borrowed
            .contains(&param.binding)
            .then(|| FunctionBorrow::of(kind))
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        for (position, argument) in arguments.iter().enumerate() {
            self.note_mutable_borrow(callee, position, &argument.value);
        }
        self.expr(callee);
        arguments
            .iter()
            .for_each(|argument| self.expr(&argument.value));
    }

    fn note_mutable_borrow(&mut self, callee: &TypedExpr, position: usize, argument: &TypedExpr) {
        let TypedExprKind::Leaf(TypedLeaf::Local(local)) = argument.kind else {
            return;
        };
        if let Some(FunctionBorrow::Mutable) = self.argument_borrow(callee, position, argument) {
            self.mutably_borrowed_arguments.insert(local);
        }
    }
}
