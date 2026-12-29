use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::capture_taking::CaptureTaking;
use super::read_sources::ReadSources;
use super::result_reads::ResultReads;
use super::source_search::SourceSearch;
use crate::core::BindingId;
use crate::ownership::lambda_address::LambdaAddress;
use crate::ownership::loans::{LoanPlace, PossibleBorrows};
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedMatch,
};

pub struct LiveResults<'s> {
    taking: &'s CaptureTaking<'s>,
    reads: &'s ResultReads<'s>,
    sources: ReadSources,
    in_scope: Vec<BTreeSet<BindingId>>,
    closures_beside: FxHashSet<LambdaAddress>,
}

impl<'s> LiveResults<'s> {
    pub fn closures_beside(
        lambda: &TypedLambda,
        taking: &CaptureTaking<'_>,
        borrows: PossibleBorrows<'_>,
    ) -> FxHashSet<LambdaAddress> {
        let reads = ResultReads::new(borrows);
        let mut results = LiveResults {
            taking,
            reads: &reads,
            sources: SourceSearch::within(lambda, &reads),
            in_scope: Vec::new(),
            closures_beside: FxHashSet::default(),
        };
        results.function(lambda);
        results.closures_beside
    }

    fn function(&mut self, lambda: &TypedLambda) {
        self.scoped(|results| {
            results.bind(&lambda.params);
            results.block(&lambda.body);
        });
    }

    fn block(&mut self, block: &TypedBlock) {
        self.scoped(|results| {
            for item in &block.items {
                results.expr(item.expr());
                if let TypedBodyItem::Let(binder, _) = item {
                    results.bind([binder]);
                }
            }
        });
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.closure(lambda),
            TypedExprKind::Control(control) => self.control(control),
            _ => match PassedCall::of(expr) {
                Some(PassedCall { callee, arguments }) => self.call(callee, arguments),
                None => self.scoped(|results| results.values(expr.children())),
            },
        }
    }

    fn closure(&mut self, lambda: &TypedLambda) {
        let taken = self.taking.of(lambda);
        let shares = (taken.moved_or_changed().iter())
            .map(LoanPlace::root)
            .any(|local| self.in_scope.iter().any(|read| read.contains(&local)));
        if shares {
            self.closures_beside.insert(LambdaAddress::of(lambda));
        }
        self.function(lambda);
    }

    fn control(&mut self, control: &TypedControl) {
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(condition, then, otherwise) => {
                self.expr(condition);
                self.expr(then);
                self.expr(otherwise);
            }
            TypedControl::Match(matched) => self.matched(matched),
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.scoped(|results| {
            results.values([matched.value.as_ref()]);
            for arm in &matched.arms {
                results.scoped(|results| {
                    results.bind(arm.pattern.binders());
                    results.block(&arm.body);
                });
            }
        });
    }

    fn call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        let passed = arguments.iter().map(|argument| &argument.value);
        self.scoped(|results| match &callee.kind {
            TypedExprKind::Fn(repeated) => {
                results.values(passed);
                results.function(repeated);
            }
            _ => results.values(std::iter::once(callee).chain(passed)),
        });
    }

    fn values<'e>(&mut self, values: impl IntoIterator<Item = &'e TypedExpr>) {
        for value in values {
            self.expr(value);
            let read = self.reads.left_by(value);
            let behind = (read.iter()).flat_map(|local| self.sources.behind(*local));
            let left = read.iter().copied().chain(behind).collect();
            self.in_scope.push(left);
        }
    }

    fn bind<'e>(&mut self, binders: impl IntoIterator<Item = &'e TypedBinder>) {
        for binder in binders {
            self.in_scope.push(self.sources.behind(binder.binding));
        }
    }

    fn scoped(&mut self, visit: impl FnOnce(&mut Self)) {
        let outer = self.in_scope.len();
        visit(self);
        self.in_scope.truncate(outer);
    }
}
