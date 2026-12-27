use rustc_hash::FxHashSet;

use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::unborrowed::Unborrowed;
use crate::core::BindingId;

pub(super) type ReachedStruct = (BindingId, Vec<Type>);

pub(super) struct ReachingStructs<'r> {
    report: &'r InstantiationReport,
    visited: FxHashSet<GenericId>,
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

    pub(super) fn of(mut self, generic: GenericId) -> Option<Vec<ReachedStruct>> {
        self.walk(generic);
        (!self.reached_by_other).then_some(self.structs)
    }

    pub(super) fn generic_callers(mut self, generic: GenericId) -> FxHashSet<GenericId> {
        self.walk(generic);
        self.visited
    }

    pub(super) fn passing_owners(mut self, generic: GenericId) -> FxHashSet<GenericId> {
        self.walk_passed(generic);
        self.visited
    }

    pub(super) fn passed_to(mut self, generic: GenericId) -> Vec<ReachedStruct> {
        self.walk_passed(generic);
        self.structs
    }

    fn walk_passed(&mut self, generic: GenericId) {
        if !self.visited.insert(generic) {
            return;
        }
        let report = self.report;
        for used in report.passed_types_of(generic) {
            match used.passed.as_ref().map(Unborrowed::of) {
                Some(Type::Generic(caller)) => self.walk_passed(*caller),
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()));
                }
                _ => {}
            }
        }
    }

    fn walk(&mut self, generic: GenericId) {
        let report = self.report;
        for used in report.sited_uses_of(generic) {
            match used.passed.map(Unborrowed::of) {
                Some(Type::Named(owner, arguments)) => {
                    self.structs.push((*owner, arguments.clone()))
                }
                Some(Type::Generic(caller)) => {
                    if self.visited.insert(*caller) {
                        self.walk(*caller);
                    }
                }
                _ => self.reached_by_other = true,
            }
        }
    }
}
