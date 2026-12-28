use rustc_hash::FxHashSet;

use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::unborrowed::Unborrowed;
use crate::core::BindingId;

pub(super) type ReachedStruct = (BindingId, Vec<Type>);

pub(super) struct ReachingStructs<'r> {
    report: &'r InstantiationReport,
    visited: FxHashSet<(BindingId, GenericId)>,
    structs: Vec<ReachedStruct>,
    reached_by_other: bool,
}

impl<'r> ReachingStructs<'r> {
    pub(super) fn new(report: &'r InstantiationReport) -> Self {
        Self {
            report,
            visited: FxHashSet::default(),
            structs: Vec::new(),
            reached_by_other: false,
        }
    }

    pub(super) fn of(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Option<Vec<ReachedStruct>> {
        self.walk(binding, generic);
        (!self.reached_by_other).then_some(self.structs)
    }

    pub(super) fn generic_callers(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Vec<GenericId> {
        self.walk(binding, generic);
        self.visited.into_iter().map(|(_, caller)| caller).collect()
    }

    pub(super) fn passing_callers(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> FxHashSet<(BindingId, GenericId)> {
        self.walk_passed(binding, generic);
        self.visited
    }

    pub(super) fn passed_to(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Vec<ReachedStruct> {
        self.walk_passed(binding, generic);
        self.structs
    }

    fn walk_passed(&mut self, binding: BindingId, generic: GenericId) {
        for (enclosing, caller) in self.enter_impl(generic) {
            self.walk_passed(enclosing, caller);
        }
        for used in self.report.uses().passed(binding, generic) {
            let enclosing = used.enclosing;
            match used.passed.as_ref().map(Unborrowed::of) {
                Some(Type::Generic(caller)) if self.visited.insert((enclosing, *caller)) => {
                    self.walk_passed(enclosing, *caller);
                }
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()));
                }
                _ => {}
            }
        }
    }

    fn walk(&mut self, binding: BindingId, generic: GenericId) {
        for (enclosing, caller) in self.enter_impl(generic) {
            self.walk(enclosing, caller);
        }
        for used in self.report.uses().sited(binding, generic) {
            match used.passed.as_ref().map(Unborrowed::of) {
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()))
                }
                Some(Type::Generic(caller)) => {
                    if self.visited.insert((used.enclosing, *caller)) {
                        self.walk(used.enclosing, *caller);
                    }
                }
                _ => self.reached_by_other = true,
            }
        }
    }

    fn enter_impl(&mut self, parameter: GenericId) -> Vec<(BindingId, GenericId)> {
        let impls = self.report.impl_arguments();
        let mut callers = Vec::new();
        for given in impls.given_to(parameter) {
            match Unborrowed::of(given) {
                Type::Named(owner, arguments) => self.structs.push((*owner, arguments.clone())),
                Type::Generic(caller) => {
                    let enclosing = self.report.generic_definitions().definition_over(*caller);
                    callers.extend(enclosing.map(|enclosing| (enclosing, *caller)));
                }
                _ => {}
            }
        }
        callers.retain(|caller| self.visited.insert(*caller));
        callers
    }
}
