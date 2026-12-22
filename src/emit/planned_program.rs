use super::function_pointers::FunctionPointers;
use super::plan::EmitPlan;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub(super) struct PlannedProgram<'a> {
    pub(super) program: &'a TypedProgram,
    pub(super) plan: &'a EmitPlan<'a>,
    pub(super) pointers: &'a FunctionPointers,
}

impl<'a> PlannedProgram<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        pointers: &'a FunctionPointers,
    ) -> Self {
        Self {
            program,
            plan,
            pointers,
        }
    }
}
