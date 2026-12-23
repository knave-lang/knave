use rustc_hash::{FxHashMap, FxHashSet};

use super::graph::DefinitionGraph;
use super::pinning::{FunctionUses, InstantiationReport};
use super::ty::{GenericId, Type};
use crate::core::BindingId;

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
        let undecided =
            (component.iter()).filter(|member| self.report.one_type(**member).is_none());
        let members: Vec<(BindingId, &FunctionUses)> = undecided
            .filter_map(|member| Some((*member, self.report.uses_of(*member)?)))
            .collect();
        let functions = || members.iter().map(|(_, function)| *function);
        let literals = functions().flat_map(|function| &function.literal);
        self.pinned_later
            .extend(literals.map(|(generic, _)| *generic));
        if functions().all(|function| self.is_uncalled(function)) {
            self.record_uncalled(&members);
        } else if self.may_be_pinned_later(functions()) {
            let parameters = functions().flat_map(|function| &function.params);
            self.pinned_later.extend(parameters);
        }
    }

    fn is_uncalled(&self, function: &FunctionUses) -> bool {
        (function.sites.iter()).all(|site| self.uncalled.contains(&site.enclosing))
    }

    fn record_uncalled(&mut self, members: &[(BindingId, &FunctionUses)]) {
        for (binding, function) in members {
            self.uncalled.insert(*binding);
            self.of_uncalled.extend(&function.params);
        }
    }

    fn may_be_pinned_later<'f>(
        &self,
        functions: impl Iterator<Item = &'f FunctionUses> + Clone,
    ) -> bool {
        let passed = || (functions.clone()).flat_map(FunctionUses::passed_types);
        functions.clone().all(|function| !function.written)
            && passed().any(|(_, ty)| ty.is_some_and(|ty| self.is_pinned_later(ty)))
            && self.may_agree(passed())
    }

    fn may_agree<'f>(
        &self,
        mut passed: impl Iterator<Item = (GenericId, Option<&'f Type>)>,
    ) -> bool {
        let mut known = FxHashMap::default();
        passed.all(|(parameter, ty)| match ty {
            Some(ty) if ty.is_concrete() => *known.entry(parameter).or_insert(ty) == ty,
            Some(ty) => self.is_pinned_later(ty),
            None => false,
        })
    }

    fn is_pinned_later(&self, passed: &Type) -> bool {
        !passed.is_concrete() && self.mentions_only_pinned_later(passed)
    }

    fn mentions_only_pinned_later(&self, passed: &Type) -> bool {
        match passed {
            Type::Generic(generic) => self.pinned_later.contains(generic),
            Type::Var(_) => false,
            _ => (passed.parts().into_iter()).all(|part| self.mentions_only_pinned_later(part)),
        }
    }
}
