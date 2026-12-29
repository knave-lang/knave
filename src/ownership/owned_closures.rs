use super::closure_results::{ClosureResults, HandedOver};
use super::moved_captures::MovedCaptures;
use super::owned_bindings::OwnedBindings;
use super::owned_functions::OwnedFunctions;
use crate::core::BindingId;
use crate::types::{PassedCall, TypedBlock, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf};

pub(super) struct OwnedClosures<'a, 'k, 'p> {
    captures: MovedCaptures<'a>,
    results: ClosureResults<'p>,
    bound: &'k mut OwnedBindings<'p>,
}

impl<'a, 'k, 'p> OwnedClosures<'a, 'k, 'p> {
    pub(super) fn new(captures: MovedCaptures<'a>, bound: &'k mut OwnedBindings<'p>) -> Self {
        Self {
            captures,
            results: bound.results(),
            bound,
        }
    }

    pub(super) fn bound_in(
        captures: MovedCaptures<'a>,
        results: ClosureResults<'p>,
        functions: &[&TypedLambda],
    ) -> OwnedBindings<'p> {
        let stored = &results.program().ownership.stored_function_parameters;
        let given = OwnedFunctions::except(stored);
        let parameters = (functions.iter()).flat_map(|function| given.passed_to(function));
        let mut bound = OwnedBindings::new(results).owning(parameters);
        let mut closures = OwnedClosures::new(captures, &mut bound);
        (functions.iter()).for_each(|function| closures.record_bound_in(&function.body));
        bound
    }

    fn record_bound_in(&mut self, body: &TypedBlock) {
        for (binder, value) in body.let_bindings() {
            self.record(binder.binding, value);
        }
    }

    pub(super) fn record(&mut self, binding: BindingId, value: &TypedExpr) {
        if self.owns(value) {
            self.bound.record_owned(binding);
        }
        if self.returns_owned(value) {
            self.bound.record_maker(binding);
        }
    }

    fn returns_owned(&self, function: &TypedExpr) -> bool {
        match &function.kind {
            TypedExprKind::Fn(closure) => closure.body.tail().is_some_and(|tail| self.owns(tail)),
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => self.bound.is_maker(*other),
            TypedExprKind::Leaf(TypedLeaf::Global(named, _)) => self.results.is_made_by(*named),
            _ => false,
        }
    }

    fn owns(&self, value: &TypedExpr) -> bool {
        let value = value.let_block_value().unwrap_or(value);
        if !self.results.may_hold_a_closure(&value.ty) {
            return false;
        }
        match &value.kind {
            TypedExprKind::Fn(closure) => !self.captures.when_made(closure, self.bound).is_empty(),
            TypedExprKind::Leaf(TypedLeaf::Local(other)) => self.bound.is_owned(*other),
            TypedExprKind::Variant(_, payloads, _) => self.owns_each_function_of(payloads),
            TypedExprKind::Control(control) => {
                (control.results().into_iter()).any(|result| self.owns(result))
            }
            _ => PassedCall::of(value).is_some_and(|call| self.returns_owned_from(&call)),
        }
    }

    fn owns_each_function_of(&self, payloads: &[TypedExpr]) -> bool {
        let mut holding = payloads
            .iter()
            .filter(|payload| self.results.may_hold_a_closure(&payload.ty))
            .peekable();
        holding.peek().is_some() && holding.all(|payload| self.owns(payload))
    }

    fn returns_owned_from(&self, call: &PassedCall) -> bool {
        self.returns_owned(call.callee) || self.keeps_only_owned(call)
    }

    fn keeps_only_owned(&self, call: &PassedCall) -> bool {
        self.results.kept_by(call.callee).is_some_and(|kept| {
            kept.each_comes_from(|position, handed| {
                (call.arguments.get(position)).is_some_and(|argument| match handed {
                    HandedOver::ByValue => self.owns(&argument.value),
                    HandedOver::ByCalling => self.returns_owned(&argument.value),
                })
            })
        })
    }
}
