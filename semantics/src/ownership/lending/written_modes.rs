use rustc_hash::FxHashMap;

use super::mode_mismatch::ModeMismatch;
use crate::core::BindingId;
use crate::ownership::functions::{FunctionTable, ParamMode};
use crate::ownership::problems::OwnershipProblems;
use crate::types::{PendingModeCheck, TypedProgram};

pub struct WrittenModes<'a> {
    program: &'a TypedProgram,
    functions: &'a FunctionTable,
    modes: &'a FxHashMap<BindingId, ParamMode>,
}

impl<'a> WrittenModes<'a> {
    pub fn new(
        program: &'a TypedProgram,
        functions: &'a FunctionTable,
        modes: &'a FxHashMap<BindingId, ParamMode>,
    ) -> Self {
        Self {
            program,
            functions,
            modes,
        }
    }

    pub fn check(&self) -> Vec<ModeMismatch> {
        (self.program.pending_checks.modes.iter())
            .filter_map(|check| self.mismatch(check))
            .collect()
    }

    fn mismatch(&self, check: &PendingModeCheck) -> Option<ModeMismatch> {
        let function = self.functions.get(check.callee)?;
        let parameter = function.params.get(check.position)?.binding;
        let mode = (self.modes.get(&parameter).copied()).unwrap_or(ParamMode::Own);
        (!mode.accepts(check.kind)).then(|| ModeMismatch {
            parameter,
            passed: check.kind,
            diagnostic: OwnershipProblems::written_mode_mismatch(
                self.program.bindings.get(parameter).name(),
                check.kind,
                mode,
                check.span,
            ),
        })
    }
}
