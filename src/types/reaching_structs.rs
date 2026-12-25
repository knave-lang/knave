use rustc_hash::FxHashSet;

use super::pinning::{InstantiationReport, UnreachedFunctions};
use super::ty::{GenericId, Type};
use super::unborrowed::Unborrowed;
use crate::core::BindingId;

pub(super) type ReachedStruct = (BindingId, Vec<Type>);

pub(super) struct ReachingStructs<'r> {
    report: &'r InstantiationReport,
    left_out: Option<&'r UnreachedFunctions<'r>>,
    visited: FxHashSet<(BindingId, GenericId)>,
    structs: Vec<ReachedStruct>,
    reached_by_other: bool,
}

impl<'r> ReachingStructs<'r> {
    pub(super) fn new(report: &'r InstantiationReport) -> Self {
        Self {
            report,
            left_out: None,
            visited: FxHashSet::default(),
            structs: Vec::new(),
            reached_by_other: false,
        }
    }

    pub(super) fn leaving_out(self, unreached: &'r UnreachedFunctions<'r>) -> Self {
        Self {
            left_out: Some(unreached),
            ..self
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

    pub(super) fn as_passed(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Vec<ReachedStruct> {
        self.walk_passed(binding, generic);
        self.structs
    }

    fn walk_passed(&mut self, binding: BindingId, generic: GenericId) {
        for (enclosing, passed) in self.report.passed_types_of(binding, generic) {
            match passed.as_ref().map(Unborrowed::of) {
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
        for (enclosing, used) in self.report.sited_uses_of(binding, generic) {
            if self.leaves_out(enclosing) {
                continue;
            }
            match used.as_ref().map(Unborrowed::of) {
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()))
                }
                Some(Type::Generic(caller)) => {
                    if self.visited.insert((enclosing, *caller)) {
                        self.walk(enclosing, *caller);
                    }
                }
                _ => self.reached_by_other = true,
            }
        }
    }

    fn leaves_out(&self, caller: BindingId) -> bool {
        (self.left_out).is_some_and(|unreached| unreached.include(caller))
    }
}
