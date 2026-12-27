use rustc_hash::FxHashSet;

use super::closure_takers::ClosureTakers;
use super::taker_walk::TakerWalk;
use crate::core::BindingId;
use crate::ownership::parameter_uses::ParameterUses;
use crate::ownership::required_kinds::RequiredKinds;
use crate::types::{ClosureKind, TypedLambda};

pub(in crate::ownership) struct ParameterScope<'r> {
    walk: &'r TakerWalk<'r>,
    bound: FxHashSet<BindingId>,
    required: &'r mut RequiredKinds,
}

impl<'r> ParameterScope<'r> {
    pub(in crate::ownership) fn of(
        walk: &'r TakerWalk<'r>,
        required: &'r mut RequiredKinds,
    ) -> Self {
        Self {
            walk,
            bound: FxHashSet::default(),
            required,
        }
    }

    pub(in crate::ownership) fn bind_settled_parameters(
        &mut self,
        lambda: &TypedLambda,
    ) -> Vec<BindingId> {
        if !self.walk.settles(lambda) {
            return Vec::new();
        }
        let parameters: Vec<BindingId> = ClosureTakers::closures_taken_by(lambda).collect();
        self.bound.extend(&parameters);
        parameters
    }

    pub(in crate::ownership) fn bind(&mut self, binding: BindingId) {
        self.bound.insert(binding);
    }

    pub(in crate::ownership) fn contains(&self, binding: BindingId) -> bool {
        self.bound.contains(&binding)
    }

    pub(in crate::ownership) fn settle(
        &mut self,
        parameter: BindingId,
        uses: &mut ParameterUses<'_>,
        strongest: ClosureKind,
    ) {
        uses.settle_in(self.required, parameter, strongest);
    }
}
