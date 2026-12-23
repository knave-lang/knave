use rustc_hash::{FxHashMap, FxHashSet};

use super::closure_results::ClosureResults;
use super::closure_sinking::ClosureSinking;
use super::helper_closure::HelperClosure;
use super::helper_closures::HelperClosures;
use super::helper_kinds::HelperKinds;
use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::moved_captures::MovedCaptures;
use super::owned_bindings::OwnedBindings;
use super::owned_closures::OwnedClosures;
use super::owned_functions::OwnedFunctions;
use super::reachable_changes::ReachableChanges;
use super::returned_closures::{ClosuresReturnedBy, ReturnedClosures};
use crate::core::BindingId;
use crate::types::{CopyRules, DefinitionTable, TypedLambda, TypedProgram};

pub struct SunkClosures {
    hosts: FxHashMap<LambdaAddress, LambdaAddress>,
    ancestors: FxHashSet<LambdaAddress>,
}

impl SunkClosures {
    pub fn sink_all(program: &mut TypedProgram) {
        loop {
            let sunk = Self::found_in(program);
            if sunk.hosts.is_empty() {
                return;
            }
            ClosureSinking::new(sunk.hosts, sunk.ancestors).apply(program);
        }
    }

    fn found_in(program: &TypedProgram) -> Self {
        let nesting = LambdaNesting::of(program);
        let returned = ReturnedClosures::of(&nesting, program);
        let copy = CopyRules::new(&program.declarations, &program.generics);
        let definitions = DefinitionTable::of(program);
        let searches = HostSearches {
            program,
            nesting: &nesting,
            captures: MovedCaptures::of_returned(&copy, program.declarations.types()),
            results: ClosureResults::new(program, &definitions),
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
}

struct HostSearches<'p, 'k> {
    program: &'k TypedProgram,
    nesting: &'k LambdaNesting<'p>,
    captures: MovedCaptures<'k>,
    results: ClosureResults<'k>,
    kinds: HelperKinds<'k>,
}

impl<'p, 'k> HostSearches<'p, 'k> {
    fn within(&'k self, returned: &ClosuresReturnedBy<'p>) -> HostSearch<'p, 'k> {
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
        let outermost = self.nesting.outermost_around(returning);
        HostSearch {
            helpers: HelperClosures::bound_in(&returning.body, &addresses),
            closures,
            captures: self.captures,
            bound: self.owned_in(outermost, returning),
            outermost,
            program: self.program,
            kinds: &self.kinds,
        }
    }

    fn owned_in(&self, outermost: &TypedLambda, returning: &TypedLambda) -> OwnedBindings<'k> {
        let mut bound = OwnedBindings::new(self.results);
        let functions = OwnedFunctions::except(&self.program.ownership.stored_function_parameters);
        for parameter in [outermost, returning]
            .into_iter()
            .flat_map(|function| functions.passed_to(function))
        {
            bound.record_owned(parameter);
        }
        OwnedClosures::new(self.captures, &mut bound).record_bound_in(&outermost.body);
        bound
    }
}

struct HostSearch<'p, 'k> {
    closures: Vec<&'p TypedLambda>,
    helpers: Vec<HelperClosure<'p>>,
    captures: MovedCaptures<'k>,
    bound: OwnedBindings<'k>,
    outermost: &'p TypedLambda,
    program: &'k TypedProgram,
    kinds: &'k HelperKinds<'k>,
}

impl<'p, 'k> HostSearch<'p, 'k> {
    fn hosts(&self) -> FxHashMap<LambdaAddress, LambdaAddress> {
        let candidates = self.candidates();
        if candidates.is_empty() {
            return FxHashMap::default();
        }
        let changes = ReachableChanges::in_function(self.outermost, self.program);
        candidates
            .into_iter()
            .filter(|(helper, _)| self.reads_the_same(helper, &changes))
            .map(|(helper, host)| (LambdaAddress::of(helper.closure), host))
            .collect()
    }

    fn candidates(&self) -> Vec<(&HelperClosure<'p>, LambdaAddress)> {
        self.helpers
            .iter()
            .filter(|helper| self.shares_a_moved_capture(helper))
            .filter_map(|helper| Some((helper, self.only_host(helper)?)))
            .collect()
    }

    fn reads_the_same(
        &self,
        helper: &HelperClosure<'p>,
        changes: &ReachableChanges<'p, 'k>,
    ) -> bool {
        let closures = (self.closures.iter()).flat_map(|closure| closure.body.expressions());
        let changed = changes.made_by(closures.chain(helper.later_expressions()));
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
