use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::every_binder::EveryBinder;
use super::read_sources::ReadSources;
use super::result_reads::ResultReads;
use crate::core::BindingId;
use crate::ownership::loans::StoredParts;
use crate::types::{
    ChangedRoot, PassedCall, Type, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem,
    TypedControl, TypedExpr, TypedExprKind, TypedLambda,
};

pub struct SourceSearch<'s> {
    reads: &'s ResultReads<'s>,
    storing: FxHashSet<BindingId>,
    repeated: Vec<&'s [TypedBinder]>,
    found: ReadSources,
}

impl<'s> SourceSearch<'s> {
    pub fn within(lambda: &'s TypedLambda, reads: &'s ResultReads<'s>) -> ReadSources {
        let storing = (EveryBinder::within(lambda).into_iter())
            .filter(|binder| reads.may_be_kept_in(StoredParts::behind_references(&binder.ty)))
            .map(|binder| binder.binding)
            .collect();
        let mut search = Self {
            reads,
            storing,
            repeated: Vec::new(),
            found: ReadSources::default(),
        };
        search.function(lambda);
        search.found
    }

    fn function(&mut self, lambda: &'s TypedLambda) {
        self.repeated.push(&lambda.params);
        self.block(&lambda.body);
        self.repeated.pop();
    }

    fn block(&mut self, block: &'s TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bind(binder, value);
            }
            self.expr(item.expr());
        }
    }

    fn expr(&mut self, expr: &'s TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.function(lambda),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                self.expr(&matched.value);
                for arm in &matched.arms {
                    for binder in arm.pattern.binders() {
                        self.bind(binder, &matched.value);
                    }
                    self.block(&arm.body);
                }
            }
            _ => self.computed(expr),
        }
    }

    fn computed(&mut self, expr: &'s TypedExpr) {
        if let TypedExprKind::Recur(arguments) = &expr.kind {
            let parameters = self.repeated.last().copied().unwrap_or_default();
            self.bind_each(parameters, arguments);
        }
        if let Some(call) = PassedCall::of(expr) {
            self.call(&call);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn call(&mut self, call: &PassedCall<'s>) {
        if let TypedExprKind::Fn(lambda) = &call.callee.kind {
            self.bind_each(&lambda.params, call.arguments);
        }
        let read: BTreeSet<BindingId> = (call.arguments.iter())
            .flat_map(|argument| self.reads.passed_as(&argument.value))
            .collect();
        for local in self.stores_of(call) {
            self.found.add(local, read.clone());
        }
    }

    fn stores_of(&self, call: &PassedCall<'_>) -> Vec<BindingId> {
        let parameters = call.callee.ty.parameters().unwrap_or_default();
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| self.may_store(argument, parameters.get(*position)))
            .flat_map(|(_, argument)| self.reads.passed_as(&argument.value))
            .filter(|local| self.storing.contains(local))
            .collect()
    }

    fn may_store(&self, argument: &TypedArgument, parameter: Option<&Type>) -> bool {
        matches!(parameter, Some(Type::Mut(..)))
            || ChangedRoot::takes_mutably(argument, parameter)
            || self.reads.may_be_hidden_in(&argument.value.ty)
    }

    fn bind_each(&mut self, parameters: &[TypedBinder], arguments: &[TypedArgument]) {
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.bind(parameter, &argument.value);
        }
    }

    fn bind(&mut self, binder: &TypedBinder, value: &TypedExpr) {
        if self.reads.may_be_kept_in(&binder.ty) {
            self.found.add(binder.binding, self.reads.passed_as(value));
        }
    }
}
