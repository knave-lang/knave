use rustc_hash::FxHashMap;

use super::functions::{FunctionTable, ParamMode};
use super::problems::OwnershipProblems;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{PendingModeCheck, TypedProgram};

pub(super) struct WrittenModes<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    modes: &'p FxHashMap<BindingId, ParamMode>,
}

impl<'p> WrittenModes<'p> {
    pub(super) fn new(
        program: &'p TypedProgram,
        functions: &'p FunctionTable,
        modes: &'p FxHashMap<BindingId, ParamMode>,
    ) -> Self {
        Self {
            program,
            functions,
            modes,
        }
    }

    pub(super) fn check(&self) -> Diagnostics {
        (self.program.pending_mode_checks.iter())
            .filter_map(|written| self.mismatch(written))
            .collect()
    }

    fn mismatch(&self, written: &PendingModeCheck) -> Option<Diagnostic> {
        let function = self.functions.get(written.callee)?;
        let parameter = function.params.get(written.position)?.binding;
        let mode = (self.modes.get(&parameter).copied()).unwrap_or(ParamMode::Own);
        (!mode.accepts(written.kind)).then(|| {
            OwnershipProblems::written_mode_mismatch(
                self.program.bindings.get(parameter).name(),
                written.kind,
                mode,
                written.span,
            )
        })
    }
}
