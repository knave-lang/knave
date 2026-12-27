use rustc_hash::FxHashSet;

use super::parameter_ties::ParameterTies;
use super::reference_flows::ReferenceFlows;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedMatch,
};

pub(super) struct ReferenceWalk<'r> {
    flows: ReferenceFlows<'r>,
    closures: Vec<Vec<BindingId>>,
}

impl<'r> ReferenceWalk<'r> {
    pub(super) fn references_out_of(
        lambda: &TypedLambda,
        ties: &'r dyn ParameterTies,
        parameters: &'r FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        let mut walk = Self {
            flows: ReferenceFlows::new(ties, parameters),
            closures: Vec::new(),
        };
        while walk.grow_from(&lambda.body) {}
        walk.flows.leaving(lambda)
    }

    fn grow_from(&mut self, body: &TypedBlock) -> bool {
        let known = self.flows.held_mut().count();
        self.block(body);
        self.flows.held_mut().count() > known
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item {
                let references = self.flows.of(value);
                self.flows.held_mut().hold(binder.binding, references);
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Fn(lambda) => self.closure(lambda),
            _ => self.value(expr),
        }
    }

    fn matched(&mut self, matched: &TypedMatch) {
        self.expr(&matched.value);
        self.flows.bind_parts(matched);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn closure(&mut self, lambda: &TypedLambda) {
        self.closures.push(Self::parameters(lambda));
        self.block(&lambda.body);
        self.closures.pop();
    }

    fn value(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Recur(next_values) = &expr.kind {
            self.assign(self.closures.last().cloned(), next_values);
        }
        if let Some(call) = PassedCall::of(expr) {
            if let TypedExprKind::Fn(lambda) = &call.callee.kind {
                self.assign(Some(Self::parameters(lambda)), call.arguments);
            }
            self.flows.store_arguments(call);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn assign(&mut self, closure: Option<Vec<BindingId>>, values: &[TypedArgument]) {
        for (position, argument) in values.iter().enumerate() {
            let references = self.flows.of(&argument.value);
            match &closure {
                Some(parameters) => (self.flows.held_mut()).hold(parameters[position], references),
                None => self.flows.held_mut().let_leave(references),
            }
        }
    }

    fn parameters(lambda: &TypedLambda) -> Vec<BindingId> {
        (lambda.params.iter())
            .map(|parameter| parameter.binding)
            .collect()
    }
}
