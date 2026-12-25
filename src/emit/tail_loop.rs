use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{TailCalls, Type, TypedArgument, TypedExpr, TypedLambda};

pub struct TailLoop {
    function: Option<BindingId>,
    params: Vec<BindingId>,
    borrowed_mutably: FxHashSet<BindingId>,
    reassigned: FxHashSet<BindingId>,
}

impl TailLoop {
    pub fn of(function: BindingId, lambda: &TypedLambda) -> Option<Self> {
        Self::prepare(Some(function), lambda)
    }

    pub fn of_closure(lambda: &TypedLambda) -> Option<Self> {
        Self::prepare(None, lambda)
    }

    fn prepare(function: Option<BindingId>, lambda: &TypedLambda) -> Option<Self> {
        let params: Vec<BindingId> = lambda.params.iter().map(|param| param.binding).collect();
        let calls = TailCalls::of(function, lambda);
        if calls.arguments().is_empty() {
            return None;
        }
        let borrowed_mutably = lambda
            .params
            .iter()
            .filter(|param| matches!(param.ty, Type::Mut(..)))
            .map(|param| param.binding)
            .collect();
        let mut tail_loop = Self {
            function,
            params,
            borrowed_mutably,
            reassigned: FxHashSet::default(),
        };
        tail_loop.reassigned = tail_loop.reassigned_params(calls.arguments());
        Some(tail_loop)
    }

    fn reassigned_params(&self, calls: &[&[TypedArgument]]) -> FxHashSet<BindingId> {
        calls
            .iter()
            .flat_map(|arguments| {
                self.params
                    .iter()
                    .zip(arguments.iter())
                    .filter(|(param, argument)| {
                        !argument.passes_local(**param) && !self.writes_through(**param, argument)
                    })
                    .map(|(param, _)| *param)
            })
            .collect()
    }

    pub fn writes_through(&self, param: BindingId, argument: &TypedArgument) -> bool {
        self.borrowed_mutably.contains(&param) && !argument.value.ty.is_reference()
    }

    pub fn has_parameters(&self) -> bool {
        !self.params.is_empty()
    }

    pub fn changed<'e>(
        &self,
        arguments: &'e [TypedArgument],
    ) -> Vec<(BindingId, &'e TypedArgument)> {
        (self.params.iter().copied())
            .zip(arguments)
            .filter(|(param, argument)| !argument.passes_local(*param))
            .collect()
    }

    pub fn reassigns(&self, param: BindingId) -> bool {
        self.reassigned.contains(&param)
    }

    pub fn recurrence<'e>(&self, expr: &'e TypedExpr) -> Option<&'e [TypedArgument]> {
        TailCalls::recurrence(self.function, expr)
    }
}
