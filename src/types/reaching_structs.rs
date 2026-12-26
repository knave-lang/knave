use rustc_hash::FxHashSet;

use super::pinning::InstantiationReport;
use super::ty::{GenericId, Type};
use super::unborrowed::Unborrowed;
use crate::core::BindingId;

type ReachedStruct = (BindingId, Vec<Type>);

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

    pub(super) fn include_open_argument(mut self, generic: GenericId) -> bool {
        self.walk(generic);
        let mut arguments = self.structs.iter().flat_map(|(_, arguments)| arguments);
        !arguments.all(Type::is_concrete)
    }

    pub(super) fn generic_callers(mut self, generic: GenericId) -> FxHashSet<GenericId> {
        self.walk(generic);
        self.visited
    }

    pub(super) fn passing_owners(mut self, generic: GenericId) -> FxHashSet<GenericId> {
        self.walk_passed(generic);
        self.visited
    }

    fn walk_passed(&mut self, generic: GenericId) {
        if !self.visited.insert(generic) {
            return;
        }
        let report = self.report;
        for (_, passed) in report.passed_types_of(generic) {
            if let Some(Type::Generic(caller)) = passed.as_ref().map(Unborrowed::of) {
                self.walk_passed(*caller);
            }
        }
    }

    fn walk(&mut self, generic: GenericId) {
        let report = self.report;
        for (_, used) in report.sited_uses_of(generic) {
            match used.map(Unborrowed::of) {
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
