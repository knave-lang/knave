use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::closure::Closure;
use super::holders_by_loan::HoldersByLoan;
use super::loan_id::LoanId;
use super::loan_kind::SharedLoan;
use super::loan_place::LoanPlace;
use super::loan_table::LoanTable;
use super::loans_by_root::LoansByRoot;
use super::point_facts::PointFacts;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::taken_captures::TakenCaptures;
use crate::core::BindingId;

pub struct LoansBesideClosures<'b> {
    pub graph: &'b PointGraph,
    pub loans: &'b LoanTable,
    pub holders: HoldersByLoan,
    pub returned: BTreeSet<LoanId>,
}

pub struct SharedCaptures<'b> {
    beside: LoansBesideClosures<'b>,
    lent: LoansByRoot,
    dropped_late: FxHashSet<BindingId>,
}

impl<'b> SharedCaptures<'b> {
    pub fn new(beside: LoansBesideClosures<'b>, dropped_late: FxHashSet<BindingId>) -> Self {
        Self {
            lent: LoansByRoot::of(beside.loans),
            beside,
            dropped_late,
        }
    }

    pub fn are_taken_by(&self, closure: &Closure<'_>, taken: &TakenCaptures) -> bool {
        self.are_used_after(closure, &taken.changed)
            || (taken.places.iter())
                .flat_map(|place| self.loans_of(place))
                .any(|loan| self.outlives(loan, closure, &taken.roots))
    }

    fn are_used_after(&self, closure: &Closure<'_>, changed: &[BindingId]) -> bool {
        let after = self.points_after(closure, |_| false);
        (after.iter()).any(|facts| changed.iter().any(|local| Self::uses(facts, *local)))
    }

    fn loans_of(&self, place: &LoanPlace) -> impl Iterator<Item = LoanId> {
        (self.lent.lent_from(place.root()).iter().copied())
            .filter(|loan| self.beside.loans.loan(*loan).lending().overlaps(place))
    }

    fn outlives(&self, loan: LoanId, closure: &Closure<'_>, captured: &[BindingId]) -> bool {
        let lent_at = self.beside.loans.loan(loan).made_at();
        if lent_at == closure.made_at() || !self.reaches(lent_at, closure, |_| false) {
            return false;
        }
        let after = self.points_after(closure, |point| point == lent_at);
        self.beside.returned.contains(&loan)
            || after.iter().any(|facts| facts.received().contains(&loan))
            || self.beside.holders.holders(loan).any(|holder| {
                captured.contains(&holder)
                    || after.iter().any(|facts| Self::uses(facts, holder))
                    || self.is_dropped_after(holder, lent_at, closure)
            })
    }

    fn is_dropped_after(&self, holder: BindingId, lent_at: PointId, closure: &Closure<'_>) -> bool {
        self.dropped_late.contains(&holder)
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
        let whole = LoanPlace::whole(local);
        (self.beside.graph.facts(point).accesses().iter())
            .filter_map(|access| access.excluding(&whole, &SharedLoan))
            .any(|access| access.takes_the_place())
    }
}
