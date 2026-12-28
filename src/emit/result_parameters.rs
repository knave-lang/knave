use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{
    ParameterRole, Parameterized, RecordedClosures, Type, TypedLambda, TypedProgram,
};

pub(super) struct ResultParameters {
    bindings: FxHashSet<BindingId>,
}

impl ResultParameters {
    pub(super) fn of(program: &TypedProgram, lambda: &TypedLambda, ty: &Type) -> Self {
        let regions = &program.ownership.regions;
        let bindings = if RecordedClosures::new(program).includes(ty) {
            regions.of(ParameterRole::FlowsToResult, lambda)
        } else {
            (lambda.parameter_bindings())
                .filter(|binding| regions.closure_forms().lending.contains(binding))
                .collect()
        };
        Self { bindings }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.bindings.is_empty()
    }

    pub(super) fn contains(&self, parameter: BindingId) -> bool {
        self.bindings.contains(&parameter)
    }
}
