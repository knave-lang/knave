use std::collections::BTreeSet;

use super::captured_holders::CapturedHolders;
use super::closure::Closure;
use super::late_drops::LateDrops;
use super::loan_id::LoanId;
use super::loan_kind::SharedLoan;
use super::loan_place::LoanPlace;
use super::loans_beside_closures::LoansBesideClosures;
use super::loans_by_root::LoansByRoot;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_id::PointId;
use super::taking_closure::TakingClosure;
use super::temporary_scope::TemporaryScope;
use crate::core::BindingId;

pub struct SharedCaptures<'b, 'c, 'w> {
    holders: CapturedHolders<'c, 'w>,
    beside: LoansBesideClosures<'b>,
    lent: LoansByRoot,
    drops: &'b LateDrops<'b>,
}

impl<'b, 'c, 'w> SharedCaptures<'b, 'c, 'w> {
    pub fn new(
        closures: &'c [TakingClosure<'w>],
        beside: LoansBesideClosures<'b>,
        drops: &'b LateDrops<'b>,
    ) -> Self {
        Self {
            holders: CapturedHolders::among(closures, &beside),
            lent: LoansByRoot::of(beside.loans),
            beside,
            drops,
        }
    }

    pub fn are_taken_by(&self, taking: &TakingClosure<'_>) -> bool {
        let TakingClosure { closure, taken } = taking;
        self.are_used_after(closure, &taken.changed)
            || self.are_held_by_a_used_value(taking)
            || (taken.places.iter())
                .flat_map(|place| self.loans_of(place))
                .chain((taken.copied.iter()).flat_map(|copied| self.loans_excluding(copied)))
                .any(|loan| self.outlives(loan, closure))
    }

    fn are_held_by_a_used_value(&self, taking: &TakingClosure<'_>) -> bool {
        (taking.taken.roots.iter()).any(|holder| {
            let behind = self.holders.closures_behind(*holder);
            let must_stay_shared = taking.taken.possibly_copied.contains(holder)
                || (behind.iter()).any(|held| held.taken.changes_or_takes_a_possible_copy());
            must_stay_shared
                && (self.are_used_after(&taking.closure, &[*holder])
                    || behind.iter().any(|held| self.are_used_after_taken(held)))
        })
    }

    fn are_used_after_taken(&self, held: &TakingClosure<'_>) -> bool {
        let taken: Vec<_> = held.taken.places.iter().map(LoanPlace::root).collect();
        self.are_used_after(&held.closure, &taken)
    }

    fn are_used_after(&self, closure: &Closure<'_>, locals: &[BindingId]) -> bool {
        let after = self.points_after(closure, |_| false);
        (after.iter()).any(|facts| locals.iter().any(|local| Self::uses(facts, *local)))
    }

    fn loans_of(&self, place: &LoanPlace) -> impl Iterator<Item = LoanId> {
        (self.lent.lent_from(place.root()).iter().copied())
            .filter(|loan| self.beside.loans.loan(*loan).lending().overlaps(place))
    }

    fn loans_excluding(&self, copied: &PlaceAccess) -> impl Iterator<Item = LoanId> {
        (self.loans_of(copied.place()))
            .filter(|loan| (self.beside.loans.loan(*loan).lending().excluding(copied)).is_some())
    }

    fn outlives(&self, loan: LoanId, closure: &Closure<'_>) -> bool {
        let lent_at = self.beside.loans.loan(loan).made_at();
        if lent_at == closure.made_at() {
            return false;
        }
        let reached = self.with_loans_of_its_holders(loan);
        self.are_received_around(closure, &reached)
            || self.are_kept_by_a_temporary(closure, &reached)
            || (self.reaches(lent_at, closure, |_| false)
                && self.are_used_later(&reached, lent_at, closure))
    }

    fn are_received_around(&self, closure: &Closure<'_>, reached: &BTreeSet<LoanId>) -> bool {
        (self.beside.calls.iter())
            .filter(|(_, received)| !received.is_disjoint(reached))
            .any(|(call, _)| {
                call.evaluates(closure.made_at())
                    || (call.left())
                        .is_some_and(|left| self.is_open_around(left, call.made_at(), closure))
            })
    }

    fn are_kept_by_a_temporary(&self, closure: &Closure<'_>, reached: &BTreeSet<LoanId>) -> bool {
        (self.beside.temporaries.iter())
            .filter(|(temporary, _)| self.drops.use_loans_in_a(&temporary.ty))
            .filter(|(_, held)| !held.is_disjoint(reached))
            .any(|(temporary, _)| self.is_open_around(&temporary.scope, temporary.made, closure))
    }

    fn is_open_around(
        &self,
        scope: &TemporaryScope,
        opened: PointId,
        closure: &Closure<'_>,
    ) -> bool {
        opened < closure.made_at()
            && scope.is_open_at(closure.made_at())
            && self.reaches(opened, closure, |_| false)
    }

    fn are_used_later(
        &self,
        reached: &BTreeSet<LoanId>,
        lent_at: PointId,
        closure: &Closure<'_>,
    ) -> bool {
        let after = self.points_after(closure, |point| point == lent_at);
        reached.iter().any(|held| {
            self.beside.returned.contains(held)
                || self.beside.holders.holders(*held).any(|holder| {
                    after.iter().any(|facts| Self::uses(facts, holder))
                        || self.is_dropped_after(holder, lent_at, closure)
                })
        })
    }

    fn with_loans_of_its_holders(&self, loan: LoanId) -> BTreeSet<LoanId> {
        let mut reached = BTreeSet::from([loan]);
        let mut pending = vec![loan];
        while let Some(held) = pending.pop() {
            for holder in self.beside.holders.holders(held) {
                let lent = self.lent.lent_from(holder).iter().copied();
                pending.extend(lent.filter(|loan| reached.insert(*loan)));
            }
        }
        reached
    }

    fn is_dropped_after(&self, holder: BindingId, lent_at: PointId, closure: &Closure<'_>) -> bool {
        self.drops.use_loans_of(holder)
            && self.reaches(lent_at, closure, |point| self.moves(point, holder))
    }

    fn reaches(
        &self,
        start: PointId,
        closure: &Closure<'_>,
        stops_at: impl Fn(PointId) -> bool,
    ) -> bool {
        (self.beside.graph)
            .reached_after(start, stops_at)
            .contains(&closure.made_at())
    }

    fn points_after(
        &self,
        closure: &Closure<'_>,
        stops_at: impl Fn(PointId) -> bool,
    ) -> Vec<PointFacts<'b>> {
        let after = (self.beside.graph).reached_after(closure.made_at(), stops_at);
        (after.into_iter())
            .map(|point| self.beside.graph.facts(point))
            .collect()
    }

    fn uses(facts: &PointFacts<'_>, local: BindingId) -> bool {
        facts.use_of(local).is_some()
            || (facts.accesses().iter()).any(|access| access.place().root() == local)
    }

    fn moves(&self, point: PointId, local: BindingId) -> bool {
        (self.beside.graph.facts(point).accesses().iter())
            .filter(|access| access.place().root() == local)
            .filter_map(|access| access.excluding(access.place(), &SharedLoan))
            .any(|access| access.takes_the_place())
    }
}
