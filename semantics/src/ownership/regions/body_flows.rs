use rustc_hash::FxHashSet;

use super::callbacks::{CallbackBorrows, VisitedCallees};
use super::flows::LocalFlows;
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
    callees: VisitedCallees<'r>,
    calls: CallFlows,
    locals: LocalFlows,
    passes_a_lending_callback: bool,
}

impl<'r> BodyFlows<'r> {
    pub(super) fn of(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        order: Option<usize>,
    ) -> LambdaFlows {
        let mut borrows = Self::new(rules, lambda, order);
        let flows = borrows.result(lambda);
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
        let flows = borrows.result(lambda);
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
        let calls = LocalBorrowCalls::of(self.callees.rules().program(), lambda);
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
            earliest_reached: self.callees.earliest_reached(),
        }
    }

    pub(super) fn new(
        rules: &'r dyn RegionRules,
        lambda: &TypedLambda,
        order: Option<usize>,
    ) -> Self {
        Self {
            callees: VisitedCallees::new(rules, order),
            calls: CallFlows::EveryArgument,
            locals: LocalFlows::in_function(lambda),
            passes_a_lending_callback: false,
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
        let parameters = self.callees.parameters_of(call.callee);
        calls
            .higher_ranked_locals(call, &parameters)
            .flat_map(|local| self.locals.of(local))
            .collect()
    }

    pub(super) fn result(&mut self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let mut flows = self.block(&lambda.body);
        if self.passes_a_lending_callback {
            flows.extend(self.returned_by_callbacks(lambda));
        }
        flows
    }

    fn returned_by_callbacks(&mut self, lambda: &TypedLambda) -> FxHashSet<BindingId> {
        let tables = self.callees.rules().callback_tables();
        let mut borrowed = CallbackBorrows::returned_by(lambda, tables, &mut self.callees);
        borrowed.retain(|binding| self.locals.is_a_parameter(*binding));
        borrowed
    }

    pub(super) fn block(&mut self, block: &TypedBlock) -> FxHashSet<BindingId> {
        for item in &block.items {
            if let TypedBodyItem::Let(binder, value) = item {
                let flows = self.bound(value);
                self.locals.bind(binder.binding, flows);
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
        if !self.callees.rules().carries_borrow(&expr.ty) {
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
        self.passes_a_lending_callback |= self.is_any_a_lending_callback(arguments);
        let mut flows = self.callee(callee, arguments);
        if self.calls == CallFlows::EveryArgument {
            flows.extend(self.children(call));
        }
        flows
    }

    fn is_any_a_lending_callback(&self, arguments: &[TypedArgument]) -> bool {
        let program = self.callees.rules().program();
        (arguments.iter()).any(|argument| program.is_function_returning_borrow(&argument.value.ty))
    }

    fn callee(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) -> FxHashSet<BindingId> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.locals.of(binding),
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                self.passed_on(binding, arguments)
            }
            _ => FxHashSet::default(),
        }
    }

    fn passed_on(
        &mut self,
        callee: BindingId,
        arguments: &[TypedArgument],
    ) -> FxHashSet<BindingId> {
        let parameters = self.callees.parameters_of(callee);
        parameters
            .matched(arguments)
            .filter(|matched| matched.shared)
            .flat_map(|matched| self.bound(&matched.argument.value))
            .collect()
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

#[cfg(test)]
mod tests {
    use super::BodyFlows;
    use crate::ownership::regions::checked_program::CheckedProgram;
    use crate::ownership::regions::result_borrows::ResultBorrows;
    use crate::types::{DefinitionTable, TypedBodyItem, TypedExprKind};

    #[test]
    fn a_name_that_a_closure_captures_does_not_flow_as_its_parameter() {
        let checked = CheckedProgram::of(
            "(defn printed ((name (ref string)))
               (local chosen
                 (fn (i) (first (unwrap (last (collect (map (iter (vec 1 2))
                           (fn (j) (pair name 1)))))))))
               (println (chosen 1)))
             (defn main () (printed (ref (str \"a\"))))",
        );
        let definitions = DefinitionTable::of(checked.program());
        let borrows = ResultBorrows::new(checked.program(), &definitions);
        let Some(TypedBodyItem::Let(_, bound)) = checked.lambda("printed").body.items.first()
        else {
            panic!("the function starts with a `local`");
        };
        let TypedExprKind::Fn(closure) = &bound.kind else {
            panic!("the `local` binds a closure");
        };
        assert!(BodyFlows::of(&borrows, closure, None).flows.is_empty());
    }

    #[test]
    fn a_number_that_a_callback_returns_is_no_flow() {
        let checked = CheckedProgram::of(
            "(defn counted ((name (ref string)) (count int))
               (unwrap (map-some (some 1) (fn (i) (pair name count)))))
             (defn main () (println (first (counted (ref (str \"a\")) 1))))",
        );
        let definitions = DefinitionTable::of(checked.program());
        let borrows = ResultBorrows::new(checked.program(), &definitions);
        let counted = checked.lambda("counted");
        let flows = BodyFlows::of(&borrows, counted, None).flows;
        assert_eq!(checked.parameter_names(counted, &flows), ["name"]);
    }

    #[test]
    fn a_closure_that_a_callback_calls_gives_no_flow() {
        let checked = CheckedProgram::of(
            "(defn chosen ((name (ref string)))
               (local same (fn (i) name))
               (first (unwrap (last (collect (map (iter (vec 1 2))
                 (fn (i) (pair (same i) i))))))))
             (defn main () (println (chosen (ref (str \"a\")))))",
        );
        let definitions = DefinitionTable::of(checked.program());
        let borrows = ResultBorrows::new(checked.program(), &definitions);
        let chosen = checked.lambda("chosen");
        assert!(BodyFlows::of(&borrows, chosen, None).flows.is_empty());
    }
}
