use rustc_hash::FxHashMap;

use super::problems::OwnershipProblems;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::modes::FunctionTable;
use crate::types::{ParamMode, PendingModeCheck, TypedProgram};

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

    pub fn check(&self) -> Diagnostics {
        (self.program.pending_mode_checks.iter())
            .filter_map(|check| self.mismatch(check))
            .collect()
    }

    fn mismatch(&self, check: &PendingModeCheck) -> Option<Diagnostic> {
        let function = self.functions.get(check.callee)?;
        let parameter = function.params.get(check.position)?.binding;
        let mode = (self.modes.get(&parameter).copied()).unwrap_or(ParamMode::Own);
        (!mode.accepts(check.kind)).then(|| {
            OwnershipProblems::written_mode_mismatch(
                self.program.bindings.get(parameter).name(),
                check.kind,
                mode,
                check.span,
            )
        })
    }
}
