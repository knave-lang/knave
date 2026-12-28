mod passages;

use rustc_hash::FxHashSet;

use super::function_uses::{DefinitionUses, NamedUse, SitedUse};
use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::unborrowed::Unborrowed;
use crate::core::BindingId;

pub(super) use passages::{Passages, ReachedStruct};

type UsesOf = fn(&DefinitionUses, BindingId, GenericId) -> Vec<SitedUse>;

pub(super) struct ReachingStructs<'r> {
    report: &'r InstantiationReport,
    uses_of: UsesOf,
    visited: FxHashSet<(BindingId, GenericId)>,
    structs: Vec<ReachedStruct>,
    passages: Passages,
    reached_by_other: bool,
}

impl<'r> ReachingStructs<'r> {
    pub(super) fn new(report: &'r InstantiationReport) -> Self {
        Self {
            report,
            uses_of: DefinitionUses::sited,
            visited: FxHashSet::default(),
            structs: Vec::new(),
            passages: Passages::default(),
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
        self.uses_of = DefinitionUses::passed;
        self.walk(binding, generic);
        self.visited
    }

    pub(super) fn passed_to(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Vec<ReachedStruct> {
        self.uses_of = DefinitionUses::passed;
        self.walk(binding, generic);
        self.structs
    }

    pub(super) fn passages_to(mut self, binding: BindingId, generic: GenericId) -> Passages {
        self.uses_of = DefinitionUses::passed;
        self.walk(binding, generic);
        self.passages.passed_on_by = self.visited;
        self.passages
    }

    fn walk(&mut self, binding: BindingId, generic: GenericId) {
        self.record_structs_given_to_impl(generic);
        self.record_passages_to_impl(generic);
        for (enclosing, caller) in self.callers_giving_to_impl(generic) {
            self.walk_caller(enclosing, caller);
        }
        for used in (self.uses_of)(self.report.uses(), binding, generic) {
            if let Some(passed) = &used.passed {
                self.record_passage(passed, used.naming(binding));
            }
            match used.passed.as_ref().map(Unborrowed::of) {
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()));
                }
                Some(Type::Generic(caller)) => self.walk_caller(used.enclosing, *caller),
                _ => self.reached_by_other = true,
            }
        }
    }

    fn record_structs_given_to_impl(&mut self, parameter: GenericId) {
        let given = self.report.impl_arguments().given_to(parameter).iter();
        let structs = given.filter_map(|given| match Unborrowed::of(given) {
            Type::Named(owner, arguments) => Some((*owner, arguments.clone())),
            _ => None,
        });
        self.structs.extend(structs);
    }

    fn record_passages_to_impl(&mut self, parameter: GenericId) {
        for (given, passed_by) in self.report.impl_arguments().passed_to(parameter) {
            self.record_passage(given, *passed_by);
        }
    }

    fn record_passage(&mut self, passed: &Type, passed_by: NamedUse) {
        match Unborrowed::of(passed) {
            Type::Named(owner, arguments) => {
                let fixed = (*owner, arguments.clone());
                self.passages.fixing.push((fixed, passed_by));
            }
            Type::Generic(_) => self.passages.relaying.push(passed_by),
            _ => {}
        }
    }

    fn callers_giving_to_impl(&self, parameter: GenericId) -> Vec<(BindingId, GenericId)> {
        let definitions = self.report.generic_definitions();
        let given = self.report.impl_arguments().given_to(parameter).iter();
        given
            .filter_map(|given| match Unborrowed::of(given) {
                Type::Generic(caller) => Some((definitions.definition_over(*caller)?, *caller)),
                _ => None,
            })
            .collect()
    }

    fn walk_caller(&mut self, enclosing: BindingId, caller: GenericId) {
        if self.visited.insert((enclosing, caller)) {
            self.walk(enclosing, caller);
        }
    }
}
