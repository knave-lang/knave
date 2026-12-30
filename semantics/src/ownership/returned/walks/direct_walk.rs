use rustc_hash::FxHashSet;

use super::bound_values::BoundValues;
use super::returning_function::ReturningFunction;
use crate::core::BindingId;
use crate::ownership::returned::calls::ReturnedCalls;
use crate::ownership::returned::values::DirectLoans;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedStructExpr,
};

pub struct DirectWalk<'w, 'p> {
    function: ReturningFunction<'p>,
    calls: &'w ReturnedCalls<'p>,
    loans: &'w DirectLoans<'p>,
    bound: BoundValues<'p>,
    followed: FxHashSet<BindingId>,
    temporaries: Vec<&'p TypedExpr>,
}

impl<'w, 'p> DirectWalk<'w, 'p> {
    pub fn of(
        function: ReturningFunction<'p>,
        calls: &'w ReturnedCalls<'p>,
        loans: &'w DirectLoans<'p>,
    ) -> Self {
        Self {
            function,
            calls,
            loans,
            bound: BoundValues::within(function.lambda()),
            followed: FxHashSet::default(),
            temporaries: Vec::new(),
        }
    }

    pub fn temporaries(mut self) -> Vec<&'p TypedExpr> {
        if self.function.is_a_definition_of_one_type() {
            self.follow_each(self.function.result());
        }
        self.temporaries
    }

    fn follow(&mut self, value: &'p TypedExpr) {
        if self.loans.may_reach(value) {
            self.follow_a_borrower(value);
        }
    }

    fn follow_a_borrower(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.follow_a_name(*binding),
            TypedExprKind::Borrow(_, lent) => self.collect_if_dropped(lent),
            TypedExprKind::Call(callee, arguments) => {
                self.follow_a_call(PassedCall { callee, arguments });
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.follow_each(fields.iter().map(|(_, field)| field));
            }
            TypedExprKind::Variant(_, payloads, _) => self.follow_each(payloads),
            TypedExprKind::Control(control) => self.follow_each(control.results()),
            _ => {}
        }
    }

    fn follow_each(&mut self, values: impl IntoIterator<Item = &'p TypedExpr>) {
        for value in values {
            self.follow(value);
        }
    }

    fn follow_a_name(&mut self, binding: BindingId) {
        if self.followed.insert(binding) {
            self.follow_each(self.bound.value_of(binding));
        }
    }

    fn follow_a_call(&mut self, call: PassedCall<'p>) {
        for argument in self.calls.tied_arguments_of(call) {
            self.follow_an_argument(argument);
        }
    }

    fn follow_an_argument(&mut self, argument: &'p TypedArgument) {
        match argument.borrow {
            Borrow::Shared => self.collect_if_dropped(&argument.value),
            Borrow::None | Borrow::Passthrough if argument.value.ty.is_reference() => {
                self.follow(&argument.value);
            }
            _ => {}
        }
    }

    fn collect_if_dropped(&mut self, lent: &'p TypedExpr) {
        if self.loans.dangle_from(lent) {
            self.temporaries.push(lent);
        }
    }
}
