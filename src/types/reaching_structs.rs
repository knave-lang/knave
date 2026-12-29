mod reached_struct;

use rustc_hash::FxHashSet;

use super::pinning::{GivenType, GivenTypes, InstantiationReport};
use super::ty::GenericId;
use crate::core::BindingId;

pub(super) use reached_struct::ReachedStruct;

type GivenTo<'r> = fn(&GivenTypes<'r>, BindingId, GenericId) -> Vec<GivenType>;

pub(super) struct ReachingStructs<'r> {
    given: GivenTypes<'r>,
    given_to: GivenTo<'r>,
    visited: FxHashSet<(BindingId, GenericId)>,
    structs: Vec<ReachedStruct>,
    reached_by_other: bool,
}

impl<'r> ReachingStructs<'r> {
    pub(super) fn new(report: &'r InstantiationReport) -> Self {
        Self {
            given: GivenTypes::new(report),
            given_to: GivenTypes::resolved,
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
        self.given_to = GivenTypes::as_passed;
        self.walk(binding, generic);
        self.visited
    }

    pub(super) fn passed_to(
        mut self,
        binding: BindingId,
        generic: GenericId,
    ) -> Vec<ReachedStruct> {
        self.given_to = GivenTypes::as_passed;
        self.walk(binding, generic);
        self.structs
    }

    fn walk(&mut self, binding: BindingId, generic: GenericId) {
        for given in (self.given_to)(&self.given, binding, generic) {
            match given {
                GivenType::Struct(owner, arguments) => self.structs.push((owner, arguments)),
                GivenType::CallerParameter(caller, parameter) => {
                    self.walk_caller(caller, parameter);
                }
                GivenType::Other => self.reached_by_other = true,
            }
        }
    }

    fn walk_caller(&mut self, caller: BindingId, parameter: GenericId) {
        if self.visited.insert((caller, parameter)) {
            self.walk(caller, parameter);
        }
    }
}
