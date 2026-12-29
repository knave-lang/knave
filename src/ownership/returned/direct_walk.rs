use rustc_hash::{FxHashMap, FxHashSet};

use super::direct_loans::DirectLoans;
use super::returned_calls::ReturnedCalls;
use crate::core::BindingId;
use crate::types::{
    Borrow, PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLambda, TypedLeaf,
    TypedStructExpr,
};

pub struct DirectWalk<'w, 'p> {
    calls: &'w ReturnedCalls<'p>,
    loans: &'w DirectLoans<'p>,
    bound: FxHashMap<BindingId, &'p TypedExpr>,
    followed: FxHashSet<BindingId>,
    temporaries: Vec<&'p TypedExpr>,
}

impl<'w, 'p> DirectWalk<'w, 'p> {
    pub fn within(
        lambda: &'p TypedLambda,
        calls: &'w ReturnedCalls<'p>,
        loans: &'w DirectLoans<'p>,
    ) -> Self {
        Self {
            calls,
            loans,
            bound: (lambda.body.let_bindings())
                .map(|(binder, value)| (binder.binding, value))
                .collect(),
            followed: FxHashSet::default(),
            temporaries: Vec::new(),
        }
    }

    pub fn temporaries_of(mut self, result: &'p TypedExpr) -> Vec<&'p TypedExpr> {
        self.follow(result);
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
            self.follow_each(self.bound.get(&binding).copied());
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
