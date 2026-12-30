use rustc_hash::FxHashSet;

use crate::types::{
    ParameterRole, Parameterized, RecordedClosures, Type, TypedLambda, TypedProgram,
};

pub(super) struct ReturnedParameters<'p> {
    program: &'p TypedProgram,
}

impl<'p> ReturnedParameters<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self { program }
    }

    pub(super) fn positions(&self, closure: &TypedLambda, ty: &Type) -> FxHashSet<usize> {
        let regions = &self.program.ownership.regions;
        if RecordedClosures::new(self.program).includes(ty) {
            closure.positions_of(&regions.of(ParameterRole::FlowsToResult, closure))
        } else {
            closure.positions_of(&regions.closure_forms().lending)
        }
    }
}
