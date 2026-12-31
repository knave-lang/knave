use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::regions::region_rules::RegionRules;
use crate::ownership::regions::store_sites::{StoreSite, StoreSites};
use crate::ownership::subtree::Subtree;
use crate::types::{
    PassedCall, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf,
};

pub(super) struct ResultSources<'r, 'e> {
    rules: &'r dyn RegionRules,
    values: FxHashMap<BindingId, Vec<&'e TypedExpr>>,
    leaving: Vec<&'e TypedExpr>,
}

impl<'r, 'e> ResultSources<'r, 'e> {
    pub(super) fn of(rules: &'r dyn RegionRules, lambda: &'e TypedLambda) -> Self {
        let mut sources = Self {
            rules,
            values: FxHashMap::default(),
            leaving: lambda.body.tail().into_iter().collect(),
        };
        sources.bind_block(&lambda.body);
        for expr in lambda.body.expressions().flat_map(Subtree::of) {
            sources.bind_in(expr);
        }
        for site in StoreSites::of(rules, lambda) {
            sources.store(&site, lambda);
        }
        sources
    }

    pub(super) fn calls(self) -> Vec<PassedCall<'e>> {
        let mut reached = FxHashSet::default();
        let mut calls = Vec::new();
        let mut open = self.leaving.clone();
        while let Some(expr) = open.pop() {
            if !self.rules.carries_borrow(&expr.ty) {
                continue;
            }
            calls.extend(PassedCall::of(expr));
            match &expr.kind {
                TypedExprKind::Leaf(TypedLeaf::Local(local)) if reached.insert(*local) => {
                    open.extend(self.values.get(local).into_iter().flatten());
                }
                TypedExprKind::Control(control) => open.extend(control.tails()),
                TypedExprKind::Fn(lambda) => open.extend(lambda.body.tail()),
                _ => open.extend(expr.children()),
            }
        }
        calls
    }

    fn bind_in(&mut self, expr: &'e TypedExpr) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => self.bind_block(&lambda.body),
            TypedExprKind::Control(TypedControl::Block(block)) => self.bind_block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => {
                for arm in &matched.arms {
                    for binder in arm.pattern.binders() {
                        self.bind(binder.binding, &matched.value);
                    }
                    self.bind_block(&arm.body);
                }
            }
            TypedExprKind::Recur(arguments) => {
                (self.leaving).extend(arguments.iter().map(|argument| &argument.value));
            }
            _ => self.bind_loop(expr),
        }
    }

    fn bind_loop(&mut self, expr: &'e TypedExpr) {
        if let Some(call) = PassedCall::of(expr)
            && let Some(body) = call.immediate_lambda()
        {
            self.bind_parameters(&body.params, call.arguments);
        }
    }

    fn bind_parameters(&mut self, parameters: &[TypedBinder], arguments: &'e [TypedArgument]) {
        for (parameter, argument) in parameters.iter().zip(arguments) {
            self.bind(parameter.binding, &argument.value);
        }
    }

    fn bind_block(&mut self, block: &'e TypedBlock) {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                self.bind(binder.binding, value);
            }
        }
    }

    fn store(&mut self, site: &StoreSite<'e>, lambda: &TypedLambda) {
        match site.target.root() {
            Some(root) if lambda.params.iter().all(|param| param.binding != root) => {
                self.bind(root, site.value);
            }
            _ => self.leaving.push(site.value),
        }
    }

    fn bind(&mut self, local: BindingId, value: &'e TypedExpr) {
        self.values.entry(local).or_default().push(value);
    }
}
