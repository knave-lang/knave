use rustc_hash::FxHashMap;

use super::TypeChecker;
use crate::core::{BindingArena, BindingId};
use crate::types::field_copies::{
    CopyCheckContext, CopyContext, CopyFailure, CopyProblems, PlannedCopy, StartedCopies,
};
use crate::types::finalize::Finalizer;
use crate::types::graph::Definition;
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::obligations::ObligationPass;

impl CopyCheckContext for TypeChecker {
    fn copy_context(&mut self) -> &mut CopyContext {
        &mut self.collected.copies
    }

    fn copied_bindings(&mut self) -> &mut BindingArena {
        &mut self.bindings
    }

    fn pin_copy(&mut self, copy: BindingId, planned: &PlannedCopy) {
        let starting = planned.starting_type(|| self.unifier.fresh());
        self.schemes.schemes.pin(copy, starting);
    }

    fn start_copies(&mut self, copies: &[&Definition]) -> StartedCopies {
        let (reported, warned) = (self.reports.diagnostics.len(), self.reports.warnings.len());
        let waiting = self.unifier.obligations().take();
        self.definition_facts().record(copies.iter().copied());
        let typed = FxHashMap::from_iter(self.check_component(copies));
        self.reports.warnings.split_off(warned);
        StartedCopies {
            typed,
            waiting: self.unifier.obligations().replace(waiting),
            problems: self.reports.diagnostics.split_off(reported),
        }
    }

    fn finish_copies(&mut self, copies: &[BindingId], started: &mut StartedCopies) {
        let (reported, warned) = (self.reports.diagnostics.len(), self.reports.warnings.len());
        let waiting = std::mem::take(&mut started.waiting);
        self.unifier.obligations().replace(waiting);
        Finalizer::new(self).definitions(copies.iter().copied(), &mut started.typed);
        ObligationDischarge::new(self).discharge_obligations(ObligationPass::Final);
        self.reports.warnings.split_off(warned);
        (started.problems).extend(self.reports.diagnostics.split_off(reported));
    }

    fn report_copies(&mut self, failures: &[CopyFailure<'_>]) {
        let problems = CopyProblems::new(&self.bindings, self.display(), &self.reports.diagnostics);
        let merged = problems.of(failures);
        self.reports.diagnostics.extend(merged);
    }
}
