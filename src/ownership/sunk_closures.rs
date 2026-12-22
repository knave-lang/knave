use rustc_hash::{FxHashMap, FxHashSet};

use super::bound_closure_kinds::BoundClosureKinds;
use super::closure_sinking::ClosureSinking;
use super::consumed_captures::ConsumedCaptures;
use super::helper_closure::HelperClosure;
use super::helper_closures::HelperClosures;
use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::moved_captures::MovedCaptures;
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
        let captures = MovedCaptures::new(&copy, program.declarations.types().structs());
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
    captures: MovedCaptures<'a>,
    consumed: ConsumedCaptures<'a>,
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
            closures,
            captures,
            consumed: ConsumedCaptures::new(program),
        }
    }

    fn hosts(&self) -> FxHashMap<LambdaAddress, LambdaAddress> {
        let bound = self.owned_helpers();
        let movable = self.movable_helpers();
        let mut hosts = FxHashMap::default();
        for helper in self.helpers.iter().rev() {
            if self.shares_a_moved_capture(helper, &bound)
                && movable.contains(&helper.binding)
                && let Some(host) = self.only_host(helper, &hosts)
            {
                hosts.insert(LambdaAddress::of(helper.closure), host);
            }
        }
        hosts
    }

    fn owned_helpers(&self) -> BoundClosureKinds {
        let mut bound = BoundClosureKinds::default();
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
            if !helper.may_change_a_capture(&movable, &self.closures)
                && !self.consumed.any_in(helper.closure)
            {
                movable.insert(helper.binding);
            }
        }
        movable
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

    fn only_host(
        &self,
        helper: &HelperClosure,
        hosts: &FxHashMap<LambdaAddress, LambdaAddress>,
    ) -> Option<LambdaAddress> {
        let callers: FxHashSet<LambdaAddress> = helper
            .calling_closures()?
            .into_iter()
            .map(|caller| hosts.get(&caller).copied().unwrap_or(caller))
            .collect();
        let mut callers = callers.into_iter();
        match (callers.next(), callers.next()) {
            (Some(host), None) => Some(host),
            _ => None,
        }
    }
}
