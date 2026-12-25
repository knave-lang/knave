use rustc_hash::FxHashMap;

use super::functions::{FunctionTable, ParamMode};
use super::problems::OwnershipProblems;
use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
use crate::types::PendingModeCheck;

pub(super) struct WrittenModes<'a> {
    functions: &'a FunctionTable,
    modes: &'a FxHashMap<BindingId, ParamMode>,
    bindings: &'a BindingArena,
}

impl<'a> WrittenModes<'a> {
    pub(super) fn new(
        functions: &'a FunctionTable,
        modes: &'a FxHashMap<BindingId, ParamMode>,
        bindings: &'a BindingArena,
    ) -> Self {
        Self {
            functions,
            modes,
            bindings,
        }
    }

    pub(super) fn mismatches(&self, checks: &[PendingModeCheck]) -> Vec<Diagnostic> {
        (checks.iter())
            .filter_map(|check| self.mismatch(check))
            .collect()
    }

    fn mismatch(&self, check: &PendingModeCheck) -> Option<Diagnostic> {
        let slot = self
            .functions
            .get(check.callee)?
            .params
            .get(check.position)?;
        let mode = (self.modes.get(&slot.binding).copied()).unwrap_or(ParamMode::Own);
        (!mode.accepts(check.kind)).then(|| {
            OwnershipProblems::written_mode_mismatch(
                self.bindings.get(slot.binding).name(),
                check.kind,
                mode,
                check.span,
            )
        })
    }
}
