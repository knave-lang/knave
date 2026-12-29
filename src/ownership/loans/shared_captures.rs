use super::captured_holders::CapturedHolders;
use super::closure::Closure;
use super::copied_closures::CopiedClosures;
use super::late_drops::LateDrops;
use super::loan_id::LoanId;
use super::loan_place::LoanPlace;
use super::loans_beside_closures::LoansBesideClosures;
use super::loans_by_root::LoansByRoot;
use super::local_uses::LocalUses;
use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::point_id::PointId;
use super::repeating_place::RepeatingPlace;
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
        let TakingClosure { closure, taken, .. } = taking;
        CopiedClosures::new(&self.holders, self.beside.graph).include(taking)
            || self.are_taken_again_by_a_closure(taking)
            || self.are_used_after(closure, taken.changed_locals())
            || self.are_held_by_a_used_value(taking)
            || (taken.moved_or_changed().iter())
                .flat_map(|place| self.loans_of(place))
                .chain((taken.copies().iter()).flat_map(|copy| self.loans_excluding(copy)))
                .any(|loan| self.outlives(loan, closure))
    }

    pub fn are_taken_around(&self, taking: &TakingClosure<'_>) -> bool {
        matches!(
            &taking.hand_overs.made_in,
            Some(place @ RepeatingPlace::TemplateArgument(_)) if self.leave(place, taking)
        )
    }

    fn are_taken_again_by_a_closure(&self, taking: &TakingClosure<'_>) -> bool {
        matches!(
            &taking.hand_overs.made_in,
            Some(place @ RepeatingPlace::ClosureBody(_)) if self.leave(place, taking)
        )
    }

    fn leave(&self, place: &RepeatingPlace, taking: &TakingClosure<'_>) -> bool {
        !self.holders.may_be_copied(taking)
            && (taking.taken.moved_or_changed().iter()).any(|taken| !place.binds(taken.root()))
    }

    fn are_held_by_a_used_value(&self, taking: &TakingClosure<'_>) -> bool {
        (taking.taken.captured_locals().iter()).any(|holder| {
            let behind = self.holders.closures_behind(*holder);
            let must_stay_shared = taking.taken.take_without_a_report(*holder)
                || (behind.iter()).any(|held| held.taken.change_or_take_without_a_report());
            must_stay_shared
                && (self.are_used_after(&taking.closure, &[*holder])
                    || behind.iter().any(|held| self.are_used_after_taken(held)))
        })
    }

    fn are_used_after_taken(&self, held: &TakingClosure<'_>) -> bool {
        let taken: Vec<_> = (held.taken.moved_or_changed().iter())
            .map(LoanPlace::root)
            .collect();
        self.are_used_after(&held.closure, &taken)
    }

    fn are_used_after(&self, closure: &Closure<'_>, locals: &[BindingId]) -> bool {
        let after = self.points_after(closure, |_| false);
        (after.iter()).any(|facts| {
            locals
                .iter()
                .any(|local| LocalUses::of(*local).are_at(facts))
        })
    }

    fn loans_of(&self, place: &LoanPlace) -> impl Iterator<Item = LoanId> {
        (self.lent.lent_from(place.root()).iter().copied())
            .filter(|loan| self.beside.loans.loan(*loan).lending().overlaps(place))
    }

    fn loans_excluding(&self, copy: &PlaceAccess) -> impl Iterator<Item = LoanId> {
        (self.loans_of(copy.place()))
            .filter(|loan| (self.beside.loans.loan(*loan).lending().excluding(copy)).is_some())
    }

    fn outlives(&self, loan: LoanId, closure: &Closure<'_>) -> bool {
        let lent_at = self.beside.loans.loan(loan).made_at();
        if lent_at == closure.made_at() {
            return false;
        }
        self.is_received_around(closure, loan)
            || self.is_kept_by_a_temporary(closure, loan)
            || (self.reaches(lent_at, closure)
                && (self.is_dropped_later(loan) || self.is_used_later(loan, closure)))
    }

    fn is_received_around(&self, closure: &Closure<'_>, loan: LoanId) -> bool {
        (self.beside.calls.iter())
            .filter(|(_, received)| received.contains(&loan))
            .any(|(call, _)| {
                call.evaluates(closure.made_at())
                    || (call.temporary_scope())
                        .is_some_and(|scope| self.is_open_around(scope, call.made_at(), closure))
            })
    }

    fn is_kept_by_a_temporary(&self, closure: &Closure<'_>, loan: LoanId) -> bool {
        (self.beside.temporaries.iter())
            .filter(|(temporary, _)| self.drops.use_loans_in_a(&temporary.ty))
            .filter(|(_, held)| held.contains(&loan))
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
            && self.reaches(opened, closure)
    }

    fn is_dropped_later(&self, loan: LoanId) -> bool {
        (self.beside.holders.holders(loan)).any(|holder| self.drops.use_loans_of(holder))
    }

    fn is_used_later(&self, loan: LoanId, closure: &Closure<'_>) -> bool {
        let lent_at = self.beside.loans.loan(loan).made_at();
        let after = self.points_after(closure, |point| point == lent_at);
        (self.beside.holders.holders(loan)).any(|holder| {
            after
                .iter()
                .any(|facts| LocalUses::of(holder).are_at(facts))
        })
    }

    fn reaches(&self, start: PointId, closure: &Closure<'_>) -> bool {
        (self.beside.graph)
            .reached_after(start, |_| false)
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
}
