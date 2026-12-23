use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_closure_kinds::BoundClosureKinds;
use super::closure_sinking::ClosureSinking;
use super::helper_closure::HelperClosure;
use super::helper_closures::HelperClosures;
use super::helper_kinds::HelperKinds;
use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::moved_captures::MovedCaptures;
use super::owned_closures::OwnedClosures;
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
        let searches = HostSearches {
            program,
            captures: MovedCaptures::of_returned(&copy, program.declarations.types()),
            kinds: HelperKinds::new(program),
        };
        let hosts: FxHashMap<_, _> = returned
            .iter()
            .filter(|returned| returned.closures.len() > 1)
            .flat_map(|returned| searches.within(returned).hosts())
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

struct HostSearches<'k> {
    program: &'k TypedProgram,
    captures: MovedCaptures<'k>,
    kinds: HelperKinds<'k>,
}

impl<'k> HostSearches<'k> {
    fn within<'p>(&'k self, returned: &ClosuresReturnedBy<'p>) -> HostSearch<'p, 'k> {
        let closures: Vec<&TypedLambda> = returned
            .closures
            .iter()
            .filter_map(|value| value.lambda_value())
            .collect();
        let addresses = closures
            .iter()
            .map(|closure| LambdaAddress::of(closure))
            .collect();
        let returning = returned.returning.lambda();
        HostSearch {
            helpers: HelperClosures::bound_in(&returning.body, &addresses),
            closures,
            captures: self.captures,
            bound: OwnedClosures::in_function(returning, self.captures, self.program),
            changes: ReachableChanges::in_function(returning),
            kinds: &self.kinds,
        }
    }
}

struct HostSearch<'p, 'k> {
    closures: Vec<&'p TypedLambda>,
    helpers: Vec<HelperClosure<'p>>,
    captures: MovedCaptures<'k>,
    bound: BoundClosureKinds<'k>,
    changes: ReachableChanges<'p>,
    kinds: &'k HelperKinds<'k>,
}

impl<'p, 'k> HostSearch<'p, 'k> {
    fn hosts(&self) -> FxHashMap<LambdaAddress, LambdaAddress> {
        self.helpers
            .iter()
            .filter(|helper| self.shares_a_moved_capture(helper))
            .filter_map(|helper| Some((helper, self.only_host(helper)?)))
            .filter(|(helper, _)| self.reads_the_same(helper))
            .map(|(helper, host)| (LambdaAddress::of(helper.closure), host))
            .collect()
    }

    fn reads_the_same(&self, helper: &HelperClosure<'p>) -> bool {
        let closures = (self.closures.iter()).flat_map(|closure| closure.body.expressions());
        let changed = (self.changes).made_by(closures.chain(helper.later_expressions()));
        !helper.captures_any(&changed) && self.kinds.only_reads(helper.binding)
    }

    fn shares_a_moved_capture(&self, helper: &HelperClosure) -> bool {
        self.captures
            .when_made(helper.closure, &self.bound)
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
