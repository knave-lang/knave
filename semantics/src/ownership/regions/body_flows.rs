use rustc_hash::FxHashSet;

use super::callee_parameters::CalleeParameters;
use super::lambda_flows::LambdaFlows;
use super::local_borrow_calls::{BorrowPassingCall, LocalBorrowCalls};
use super::local_flows::LocalFlows;
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedLeaf, TypedMatch,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum CallFlows {
    EveryArgument,
    SharedArguments,
}

pub(super) struct BodyFlows<'r> {
    rules: &'r dyn RegionRules,
    calls: CallFlows,
    locals: LocalFlows,
    earliest_reached: Option<usize>,
}

impl<'r> BodyFlows<'r> {
    pub(super) fn of(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        order: Option<usize>,
    ) -> LambdaFlows {
        let mut borrows = Self::new(rules, lambda, order);
        let flows = borrows.block(&lambda.body);
        borrows.separating_higher_ranked(flows, lambda)
    }

    pub(super) fn of_shared_arguments(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
    ) -> FxHashSet<BindingId> {
        let mut borrows = Self {
            calls: CallFlows::SharedArguments,
            ..Self::new(rules, lambda, None)
        };
        let flows = borrows.block(&lambda.body);
        if flows.is_empty() {
            return flows;
        }
        borrows.separating_higher_ranked(flows, lambda).flows
    }

    pub(super) fn separating_higher_ranked(
        &mut self,
        mut flows: FxHashSet<BindingId>,
        lambda: &TypedLambda,
    ) -> LambdaFlows {
        let calls = LocalBorrowCalls::of(self.rules.program(), lambda);
        let mut higher_ranked: FxHashSet<BindingId> = calls
            .callees
            .iter()
            .flat_map(|callee| self.locals.of(*callee))
            .collect();
        flows.retain(|binding| !higher_ranked.contains(binding));
        higher_ranked.extend(self.passed_to_higher_ranked(&calls));
        LambdaFlows {
            flows,
            higher_ranked,
            earliest_reached: self.earliest_reached,
        }
    }

    pub(super) fn new(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        order: Option<usize>,
    ) -> Self {
        Self {
            rules,
            calls: CallFlows::EveryArgument,
            locals: LocalFlows::in_function(lambda),
            earliest_reached: order,
        }
    }

    fn passed_to_higher_ranked(&mut self, calls: &LocalBorrowCalls) -> FxHashSet<BindingId> {
        calls
            .borrow_passing_calls
            .iter()
            .flat_map(|call| self.higher_ranked_in(calls, call))
            .collect()
    }

    fn higher_ranked_in(
        &mut self,
        calls: &LocalBorrowCalls,
        call: &BorrowPassingCall,
    ) -> FxHashSet<BindingId> {
        let parameters = self.callee_parameters(call.callee);
        calls
            .higher_ranked_locals(call, &parameters)
            .flat_map(|local| self.locals.of(local))
            .collect()
    }

    pub(super) fn block(&mut self, block: &TypedBlock) -> FxHashSet<BindingId> {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                let flows = self.bound(value);
                self.locals.bind(binder.binding, flows);
                let results = self.results_of(value);
                self.locals.bind_calls_of(binder.binding, results);
            }
        }
        match block.items.last() {
            Some(TypedBodyItem::Expr(expr)) => self.value(expr),
            _ => FxHashSet::default(),
        }
    }

    pub(super) fn bound(&mut self, value: &TypedExpr) -> FxHashSet<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.of(binding),
            _ => self.value(value),
        }
    }

    fn value(&mut self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        if !self.rules.carries_borrow(&expr.ty) {
            return FxHashSet::default();
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.of(*binding),
            TypedExprKind::Control(control) => self.control(control),
            _ if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) => {
                self.call(callee, arguments, expr)
            }
            TypedExprKind::Borrow(_, place) => self.borrowed(place),
            _ => self.children(expr),
        }
    }

    fn borrowed(&mut self, place: &TypedExpr) -> FxHashSet<BindingId> {
        if let TypedExprKind::Deref(reference) = &place.kind {
            return self.value(reference);
        }
        let mut flows = self.value(place);
        if let Some(root) = place.place_root() {
            flows.extend(self.locals.of(root));
        }
        flows
    }

    fn call(
        &mut self,
        callee: &TypedExpr,
        arguments: &[TypedArgument],
        call: &TypedExpr,
    ) -> FxHashSet<BindingId> {
        let mut flows = self.callee(callee, arguments);
        if self.calls == CallFlows::EveryArgument {
            flows.extend(self.children(call));
        }
        flows
    }

    fn callee(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) -> FxHashSet<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                let mut flows = self.locals.of(binding);
                flows.extend(self.results_of(callee));
                flows
            }
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                let mut flows = self.passed_on(binding, arguments);
                flows.extend(self.returned_by_callbacks(binding, arguments));
                flows
            }
            _ => FxHashSet::default(),
        }
    }

    fn passed_on(
        &mut self,
        callee: BindingId,
        arguments: &[TypedArgument],
    ) -> FxHashSet<BindingId> {
        let parameters = self.callee_parameters(callee);
        parameters
            .matched(arguments)
            .filter(|matched| matched.shared)
            .flat_map(|matched| self.bound(&matched.argument.value))
            .collect()
    }

    fn returned_by_callbacks(
        &mut self,
        callee: BindingId,
        arguments: &[TypedArgument],
    ) -> FxHashSet<BindingId> {
        (arguments.iter().enumerate())
            .filter(|(_, argument)| matches!(argument.value.ty, Type::Function(..)))
            .filter(|(position, _)| self.rules.result_may_hold_results_of(callee, *position))
            .flat_map(|(_, callback)| self.results_of(&callback.value))
            .collect()
    }

    fn results_of(&mut self, function: &TypedExpr) -> FxHashSet<BindingId> {
        match &function.kind {
            TypedExprKind::Fn(closure) => self.block(&closure.body),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.of_calls_of(*binding),
            _ => FxHashSet::default(),
        }
    }

    fn callee_parameters(&mut self, callee: BindingId) -> CalleeParameters {
        let visit = self.rules.callee_visit(callee);
        self.earliest_reached = self
            .earliest_reached
            .into_iter()
            .chain(visit.earliest_reached)
            .min();
        visit.parameters
    }

    fn control(&mut self, control: &TypedControl) -> FxHashSet<BindingId> {
        match control {
            TypedControl::Block(block) => self.block(block),
            TypedControl::If(_, then, otherwise) => self.branches(then, otherwise),
            TypedControl::Match(matched) => self.matched(matched),
        }
    }

    fn branches(&mut self, then: &TypedExpr, otherwise: &TypedExpr) -> FxHashSet<BindingId> {
        let mut flows = self.value(then);
        flows.extend(self.value(otherwise));
        flows
    }

    fn matched(&mut self, matched: &TypedMatch) -> FxHashSet<BindingId> {
        let checked = self.value(&matched.value);
        let mut flows = match self.calls {
            CallFlows::EveryArgument => checked,
            CallFlows::SharedArguments => {
                self.locals.bind_patterns_of(matched, &checked);
                FxHashSet::default()
            }
        };
        for arm in &matched.arms {
            flows.extend(self.block(&arm.body));
        }
        flows
    }

    fn children(&mut self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        expr.children()
            .into_iter()
            .flat_map(|child| self.value(child))
            .collect()
    }
}
