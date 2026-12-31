use rustc_hash::FxHashMap;

use super::TypeChecker;
use crate::core::{BindingArena, BindingId};
use crate::types::component::ComponentCheck;
use crate::types::field_copies::{
    CopyCheckContext, CopyContext, CopyFailure, CopyProblems, PlannedCopy, StartedCopies,
};
use crate::types::graph::Definition;
use crate::types::obligation_discharge::ObligationDischarge;
use crate::types::obligations::ObligationPass;
use crate::types::typed::TypedDefinition;

type TypedCopies = FxHashMap<BindingId, TypedDefinition>;

struct IsolatedCheck<'c> {
    checker: &'c mut TypeChecker,
}

impl CopyCheckContext for TypeChecker {
    fn copy_context(&mut self) -> &mut CopyContext {
        &mut self.collected.copies
    }

    fn copied_bindings(&mut self) -> &mut BindingArena {
        &mut self.bindings
    }

    fn pin_copy(&mut self, copy: BindingId, planned: &PlannedCopy) {
        let starting = planned.starting_type(|| self.unifier.variables().fresh());
        self.schemes.schemes.pin(copy, starting);
    }

    fn start_copies(&mut self, copies: &[&Definition]) -> StartedCopies {
        let mut started = StartedCopies::default();
        IsolatedCheck::new(self).run(&mut started, |checker, typed| {
            checker.definition_facts().record(copies.iter().copied());
            typed.extend(ComponentCheck::new(checker, copies).check());
        });
        started
    }

    fn finish_copies(&mut self, copies: &[BindingId], started: &mut StartedCopies) {
        IsolatedCheck::new(self).run(started, |checker, typed| {
            (checker.finalizer()).definitions(copies.iter().copied(), typed);
            ObligationDischarge::new(&mut checker.session())
                .discharge_obligations(ObligationPass::Final);
        });
    }

    fn report_copies(&mut self, failures: &[CopyFailure<'_>]) {
        let problems = CopyProblems::new(&self.bindings, self.display(), &self.reports.diagnostics);
        let merged = problems.of(failures);
        self.reports.diagnostics.extend(merged);
    }
}

impl<'c> IsolatedCheck<'c> {
    fn new(checker: &'c mut TypeChecker) -> Self {
        Self { checker }
    }

    fn run(
        self,
        started: &mut StartedCopies,
        check: impl FnOnce(&mut TypeChecker, &mut TypedCopies),
    ) {
        let checker = self.checker;
        let reported = checker.reports.diagnostics.len();
        let warned = checker.reports.warnings.len();
        let waiting = std::mem::take(&mut started.waiting);
        let outer = std::mem::replace(checker.unifier.postponed().obligations(), waiting);
        check(checker, &mut started.typed);
        started.waiting = std::mem::replace(checker.unifier.postponed().obligations(), outer);
        checker.reports.warnings.split_off(warned);
        (started.problems).extend(checker.reports.diagnostics.split_off(reported));
    }
}
