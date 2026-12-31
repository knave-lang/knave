use rustc_hash::FxHashSet;

use super::pinning::InstantiationReport;
use crate::core::BindingId;
use crate::types::instantiation::FunctionUses;
use crate::types::program::DefinitionGraph;
use crate::types::ty::{GenericId, Type};

pub struct UndecidedGenerics<'r> {
    report: &'r InstantiationReport,
    uncalled: FxHashSet<BindingId>,
    of_uncalled: FxHashSet<GenericId>,
    pinned_later: FxHashSet<GenericId>,
}

impl<'r> UndecidedGenerics<'r> {
    pub fn of(report: &'r InstantiationReport, graph: &DefinitionGraph) -> FxHashSet<GenericId> {
        let mut undecided = Self {
            report,
            uncalled: FxHashSet::default(),
            of_uncalled: FxHashSet::default(),
            pinned_later: FxHashSet::default(),
        };
        for component in graph.components().iter().rev() {
            undecided.record_component(component);
        }
        undecided.of_uncalled.extend(undecided.pinned_later);
        undecided.of_uncalled
    }

    fn record_component(&mut self, component: &[BindingId]) {
        let members: Vec<(BindingId, &FunctionUses)> = (component.iter())
            .filter_map(|member| Some((*member, self.report.uses().of(*member)?)))
            .collect();
        let functions = || members.iter().map(|(_, function)| *function);
        let literals = functions().flat_map(|function| function.target().literals().iter());
        self.pinned_later.extend(literals);
        if functions().all(|function| self.is_uncalled(function)) {
            self.record_uncalled(&members);
        } else {
            let passed: Vec<GenericId> = functions()
                .flat_map(|function| self.passed_pinned_later(function))
                .collect();
            self.pinned_later.extend(passed);
        }
    }

    fn is_uncalled(&self, function: &FunctionUses) -> bool {
        (function.target().params().iter())
            .flat_map(|param| function.sited_uses(*param))
            .all(|used| self.uncalled.contains(&used.enclosing))
    }

    fn record_uncalled(&mut self, members: &[(BindingId, &FunctionUses)]) {
        for (binding, function) in members {
            self.uncalled.insert(*binding);
            self.of_uncalled.extend(function.target().params());
        }
    }

    fn passed_pinned_later(&self, function: &FunctionUses) -> Vec<GenericId> {
        (function.target().params().iter().copied())
            .filter(|param| {
                (function.uses_of(*param))
                    .filter_map(|(_, used)| used.given_to(*param))
                    .any(|ty| self.mentions_pinned_later(ty))
            })
            .collect()
    }

    fn mentions_pinned_later(&self, passed: &Type) -> bool {
        match passed {
            Type::Generic(generic) => self.pinned_later.contains(generic),
            _ => (passed.parts().into_iter()).any(|part| self.mentions_pinned_later(part)),
        }
    }
}
