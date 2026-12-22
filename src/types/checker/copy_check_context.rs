use rustc_hash::FxHashMap;

use super::TypeChecker;
use crate::core::BindingArena;
use crate::diagnostic::Diagnostics;
use crate::types::field_copies::{CheckedCopy, CopyCheckContext, CopyProblems, PlannedCopy};
use crate::types::finalize::Finalizer;
use crate::types::graph::Definition;
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::obligations::ObligationPass;

impl CopyCheckContext for TypeChecker {
    fn copied_bindings(&mut self) -> &mut BindingArena {
        &mut self.bindings
    }

    fn check_copy(&mut self, copy: &PlannedCopy, definition: &Definition) -> CheckedCopy {
        let (reported, warned) = (self.diagnostics.len(), self.warnings.len());
        let binding = definition.binding;
        let starting = match self.schemes.schemes.pinned(copy.key.reader).is_some() {
            true => copy.pinned.clone(),
            false => copy.with_inferred_result(|| self.unifier.fresh()),
        };
        self.schemes.schemes.pin(binding, starting);
        self.collected.copies.enter(copy);
        let mut typed = FxHashMap::from_iter(self.check_component(&[definition]));
        self.collected.copies.leave();
        Finalizer::new(self).definitions(std::iter::once(binding), &mut typed);
        ObligationDischarge::new(self).discharge_obligations(ObligationPass::Final);
        self.warnings.split_off(warned);
        (typed.remove(&binding), self.diagnostics.split_off(reported))
    }

    fn report_copies(&mut self, failures: &[(&PlannedCopy, Diagnostics)]) {
        let mut problems = CopyProblems::new(&self.bindings, self.display());
        for (copy, found) in failures {
            problems.add(copy, found);
        }
        let merged = problems.into_diagnostics();
        self.diagnostics.extend(merged);
    }
}
