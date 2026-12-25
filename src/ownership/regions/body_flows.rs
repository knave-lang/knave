use rustc_hash::{FxHashMap, FxHashSet};

use super::callee_parameters::CalleeParameters;
use super::lambda_flows::LambdaFlows;
use super::local_borrow_calls::{BorrowPassingCall, LocalBorrowCalls};
use super::region_rules::RegionRules;
use crate::core::BindingId;
use crate::types::{
    PassedCall, TypedArgument, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind,
    TypedLambda, TypedLeaf, TypedMatch,
};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum CallFlows {
    EveryArgument,
    SharedArguments,
}

pub(super) struct BodyFlows<'r> {
    rules: &'r dyn RegionRules,
    calls: CallFlows,
    parameters: FxHashSet<BindingId>,
    aliases: FxHashMap<BindingId, FxHashSet<BindingId>>,
    closure_results: FxHashMap<BindingId, FxHashSet<BindingId>>,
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
            .flat_map(|callee| self.local(*callee))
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
            parameters: lambda.params.iter().map(|param| param.binding).collect(),
            aliases: FxHashMap::default(),
            closure_results: FxHashMap::default(),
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
            .flat_map(|local| self.local(local))
            .collect()
    }

    pub(super) fn block(&mut self, block: &TypedBlock) -> FxHashSet<BindingId> {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                let flows = self.bound(value);
                self.aliases.insert(binder.binding, flows);
                let made = self.made_by(value);
                self.closure_results.insert(binder.binding, made);
            }
        }
        match block.items.last() {
            Some(TypedBodyItem::Expr(expr)) => self.value(expr),
            _ => FxHashSet::default(),
        }
    }

    pub(super) fn bound(&mut self, value: &TypedExpr) -> FxHashSet<BindingId> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.local(binding),
            _ => self.value(value),
        }
    }

    fn value(&mut self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        if !self.rules.carries_borrow(&expr.ty) {
            return FxHashSet::default();
        }
        match &expr.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.local(*binding),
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
            flows.extend(self.local(root));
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
            flows.extend(self.made_by(callee));
            for argument in arguments {
                flows.extend(self.made_by(&argument.value));
            }
        }
        flows
    }

    fn made_by(&mut self, function: &TypedExpr) -> FxHashSet<BindingId> {
        match &function.kind {
            TypedExprKind::Fn(lambda) => self.block(&lambda.body),
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => {
                (self.closure_results.get(binding).cloned()).unwrap_or_default()
            }
            _ => FxHashSet::default(),
        }
    }

    fn callee(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) -> FxHashSet<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.local(binding),
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => self.passed_on(binding, arguments),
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
            TypedControl::If(_, then, otherwise) => ([then, otherwise].into_iter())
                .flat_map(|branch| self.value(branch))
                .collect(),
            TypedControl::Match(matched) => self.matched(matched),
        }
    }

    fn matched(&mut self, matched: &TypedMatch) -> FxHashSet<BindingId> {
        let checked = self.value(&matched.value);
        let mut flows = match self.calls {
            CallFlows::EveryArgument => checked,
            CallFlows::SharedArguments => self.lend_to_pattern_bindings(matched, &checked),
        };
        for arm in &matched.arms {
            flows.extend(self.block(&arm.body));
        }
        flows
    }

    fn lend_to_pattern_bindings(
        &mut self,
        matched: &TypedMatch,
        checked: &FxHashSet<BindingId>,
    ) -> FxHashSet<BindingId> {
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                self.aliases.insert(binder.binding, checked.clone());
            }
        }
        FxHashSet::default()
    }

    fn children(&mut self, expr: &TypedExpr) -> FxHashSet<BindingId> {
        expr.children()
            .into_iter()
            .flat_map(|child| self.value(child))
            .collect()
    }

    fn local(&self, binding: BindingId) -> FxHashSet<BindingId> {
        if self.parameters.contains(&binding) {
            FxHashSet::from_iter([binding])
        } else {
            self.aliases.get(&binding).cloned().unwrap_or_default()
        }
    }
}
