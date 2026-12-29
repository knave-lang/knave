use rustc_hash::FxHashSet;

use super::callee_ties::CalleeTies;
use super::in_place_call::InPlaceCall;
use super::parameter_ties::ParameterTies;
use super::reference_flows::ReferenceFlows;
use super::store::Store;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedAssignment, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedMatch,
};

pub(super) struct ReferenceWalk<'r> {
    ties: &'r dyn ParameterTies,
    flows: ReferenceFlows<'r>,
}

impl<'r> ReferenceWalk<'r> {
    pub(super) fn references_out_of(
        lambda: &TypedLambda,
        ties: &'r dyn ParameterTies,
        parameters: &'r FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        let mut walk = Self {
            ties,
            flows: ReferenceFlows::new(ties, parameters),
        };
        while walk.grow_from(lambda) {}
        walk.flows.leaving(lambda)
    }

    fn grow_from(&mut self, function: &TypedLambda) -> bool {
        let known = self.flows.count();
        self.lambda(function);
        self.flows.count() > known
    }

    fn block(&mut self, block: &TypedBlock) {
        for item in &block.items {
            self.expr(item.expr());
            if let TypedBodyItem::Let(binder, value) = item {
                self.flows.bind(binder.binding, value);
            }
        }
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            TypedExprKind::Fn(lambda) => self.lambda(lambda),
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

    fn lambda(&mut self, lambda: &TypedLambda) {
        self.block(&lambda.body);
        self.receive(InPlaceCall::values_of_each_recur(lambda));
    }

    fn value(&mut self, expr: &TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            if let TypedExprKind::Fn(lambda) = &call.callee.kind {
                self.receive(InPlaceCall::new(lambda, call.arguments).first_values());
            }
            self.store_arguments(call);
            if let TypedExprKind::Assign(assignment) = &expr.kind {
                self.store_keys(assignment, call);
            }
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn store_arguments(&mut self, call: PassedCall<'_>) {
        for Store { target, value, .. } in CalleeTies::of(self.ties, call.callee).stores() {
            let target = &call.arguments[target].value;
            self.flows.store_argument(call, value, target);
        }
    }

    fn store_keys(&mut self, assignment: &TypedAssignment, call: PassedCall<'_>) {
        for key in assignment.path.keys() {
            let place = &assignment.place().value;
            self.flows.store_argument(call, *key, place);
        }
    }

    fn receive(&mut self, values: Vec<(BindingId, &TypedExpr)>) {
        for (parameter, value) in values {
            self.flows.receive(parameter, value);
        }
    }
}
