use rustc_hash::FxHashMap;

use super::functions::{FunctionTable, ParamMode};
use super::problems::OwnershipProblems;
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::{PendingModeCheck, TypedProgram};

pub struct WrittenModes<'p> {
    program: &'p TypedProgram,
    functions: &'p FunctionTable,
    modes: &'p FxHashMap<BindingId, ParamMode>,
}

impl<'p> WrittenModes<'p> {
    pub fn new(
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

    pub fn check(&self) -> Diagnostics {
        (self.program.pending_mode_checks.iter())
            .filter_map(|check| self.mismatch(check))
            .collect()
    }

    fn mismatch(&self, check: &PendingModeCheck) -> Option<Diagnostic> {
        let slot = (self.functions.get(check.callee)?.params).get(check.position)?;
        let mode = (self.modes.get(&slot.binding).copied()).unwrap_or(ParamMode::Own);
        (!mode.accepts(check.kind)).then(|| {
            OwnershipProblems::written_mode_mismatch(
                self.program.bindings.get(slot.binding).name(),
                check.kind,
                mode,
                check.span,
            )
        })
    }
}
