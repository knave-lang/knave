use std::collections::VecDeque;

use rustc_hash::FxHashSet;

use super::owner_pass::{CallerStep, OwnerPass};
use crate::core::BindingId;
use crate::types::function_uses::SitedUse;
use crate::types::pinning::InstantiationReport;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::TypedProgram;

pub(super) struct OwnerPasses<'r> {
    report: &'r InstantiationReport,
    program: &'r TypedProgram,
    visited: FxHashSet<GenericId>,
    pending: VecDeque<(GenericId, Vec<CallerStep>)>,
    found: Vec<OwnerPass>,
}

impl<'r> OwnerPasses<'r> {
    pub(super) fn of(
        report: &'r InstantiationReport,
        program: &'r TypedProgram,
        owner: GenericId,
    ) -> Vec<OwnerPass> {
        let mut passes = Self {
            report,
            program,
            visited: FxHashSet::from_iter([owner]),
            pending: VecDeque::from([(owner, Vec::new())]),
            found: Vec::new(),
        };
        while let Some((generic, steps)) = passes.pending.pop_front() {
            passes.follow(generic, &steps);
        }
        passes.found
    }

    fn follow(&mut self, generic: GenericId, steps: &[CallerStep]) {
        for definition in ProgramDefinitions::new(self.program).generic_over(generic) {
            let callee = definition.binding;
            let uses = self.report.uses_of(callee).into_iter();
            for used in uses.flat_map(|uses| uses.passed_types(generic)) {
                if !self.is_in_a_copy(&used) {
                    self.record(callee, &used, steps);
                }
            }
        }
    }

    fn is_in_a_copy(&self, used: &SitedUse) -> bool {
        let copies = self.program.ownership.field_copies.started();
        copies.key_of(used.enclosing).is_some()
    }

    fn record(&mut self, callee: BindingId, used: &SitedUse, steps: &[CallerStep]) {
        match &used.passed {
            Some(Type::Generic(generic)) if self.visited.insert(*generic) => {
                let step = CallerStep {
                    caller: used.enclosing,
                    generic: *generic,
                    callee,
                };
                let steps = std::iter::once(step).chain(steps.iter().cloned());
                self.pending.push_back((*generic, steps.collect()));
            }
            Some(Type::Generic(_)) | None => {}
            Some(passed) => {
                let pass = OwnerPass::to(callee, passed.clone(), used);
                self.found.push(pass.through(steps.to_vec()));
            }
        }
    }
}
