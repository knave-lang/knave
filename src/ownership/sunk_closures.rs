use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_closure_kinds::BoundClosureKinds;
use super::closure_sinking::ClosureSinking;
use super::consumed_captures::ConsumedCaptures;
use super::helper_closure::HelperClosure;
use super::helper_closures::HelperClosures;
use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::moved_captures::MovedCaptures;
use super::reachable_changes::ReachableChanges;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use crate::core::BindingId;
use crate::types::{CopyRules, TypedLambda, TypedProgram};

pub struct SunkClosures {
    hosts: FxHashMap<LambdaAddress, LambdaAddress>,
    ancestors: FxHashSet<LambdaAddress>,
}

impl SunkClosures {
    pub fn of(
        returned: &ReturnedClosures<'_>,
        nesting: &LambdaNesting<'_>,
        program: &TypedProgram,
    ) -> Self {
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let captures = MovedCaptures::new(&copy, program.declarations.types());
        let hosts: FxHashMap<_, _> = returned
            .iter()
            .filter(|returned| returned.closures.len() > 1)
            .flat_map(|returned| HostSearch::of(returned, captures, program).hosts())
            .collect();
        let moving = hosts.iter().flat_map(|(helper, host)| [*helper, *host]);
        let ancestors = nesting.ancestors_of(&moving.collect());
        Self { hosts, ancestors }
    }

    pub fn is_empty(&self) -> bool {
        self.hosts.is_empty()
    }

    pub fn sink(self, program: &mut TypedProgram) {
        ClosureSinking::new(self.hosts, self.ancestors).apply(program);
    }
}

struct HostSearch<'p, 'a> {
    closures: Vec<&'p TypedLambda>,
    helpers: Vec<HelperClosure<'p>>,
    changes: ReachableChanges<'p>,
    captures: MovedCaptures<'a>,
    consumed: ConsumedCaptures<'a>,
    generic_results: &'a FxHashSet<BindingId>,
}

impl<'p, 'a> HostSearch<'p, 'a> {
    fn of(
        returned: &ClosuresReturnedBy<'p>,
        captures: MovedCaptures<'a>,
        program: &'a TypedProgram,
    ) -> Self {
        let closures: Vec<&TypedLambda> = returned
            .closures
            .iter()
            .filter_map(|value| value.lambda_value())
            .collect();
        let addresses = closures
            .iter()
            .map(|closure| LambdaAddress::of(closure))
            .collect();
        let body = &returned.returning.lambda().body;
        Self {
            helpers: HelperClosures::bound_in(body, &addresses),
            changes: ReachableChanges::in_function(returned.returning.lambda()),
            closures,
            captures,
            consumed: ConsumedCaptures::new(program),
            generic_results: &program.ownership.generic_results,
        }
    }

    fn hosts(&self) -> FxHashMap<LambdaAddress, LambdaAddress> {
        let bound = self.owned_helpers();
        let movable = self.movable_helpers();
        let mut hosts = FxHashMap::default();
        for helper in self.helpers.iter().rev() {
            if self.shares_a_moved_capture(helper, &bound)
                && movable.contains(&helper.binding)
                && let Some(host) = self.only_host(helper)
            {
                hosts.insert(LambdaAddress::of(helper.closure), host);
            }
        }
        hosts
    }

    fn owned_helpers(&self) -> BoundClosureKinds<'a> {
        let mut bound = BoundClosureKinds::new(self.generic_results);
        for helper in &self.helpers {
            let moved = self.captures.when_moved_into(helper.closure, &bound);
            if !moved.is_empty() {
                bound.record_owned(helper.binding);
            }
        }
        bound
    }

    fn movable_helpers(&self) -> FxHashSet<BindingId> {
        let mut movable = FxHashSet::default();
        for helper in &self.helpers {
            if helper.calls_only(&movable)
                && self.reads_the_same(helper)
                && !self.consumed.any_in(helper.closure)
            {
                movable.insert(helper.binding);
            }
        }
        movable
    }

    fn reads_the_same(&self, helper: &HelperClosure<'p>) -> bool {
        let closures = (self.closures.iter()).flat_map(|closure| closure.body.expressions());
        let changed = (self.changes).made_by(closures.chain(helper.later_expressions()));
        !helper.captures_any(&changed)
    }

    fn shares_a_moved_capture(&self, helper: &HelperClosure, bound: &BoundClosureKinds) -> bool {
        self.captures
            .when_moved_into(helper.closure, bound)
            .iter()
            .map(|captured| captured.place.root)
            .any(|local| {
                helper.is_followed_by_a_use_of(local)
                    || self.is_read_by_another_closure(local, helper.closure)
            })
    }

    fn is_read_by_another_closure(&self, local: BindingId, closure: &TypedLambda) -> bool {
        self.closures
            .iter()
            .filter(|other| LambdaAddress::of(other) != LambdaAddress::of(closure))
            .flat_map(|other| other.body.expressions())
            .any(|expr| expr.mentions_local(local))
    }

    fn only_host(&self, helper: &HelperClosure) -> Option<LambdaAddress> {
        let callers: FxHashSet<LambdaAddress> = helper.calling_closures()?.into_iter().collect();
        let mut callers = callers.into_iter();
        match (callers.next(), callers.next()) {
            (Some(host), None) => Some(host),
            _ => None,
        }
    }
}
