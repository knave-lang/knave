use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use super::given_holdings::GivenHoldings;
use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;

pub type HeldPoint = (BindingId, PointId);

struct Taker {
    binding: BindingId,
    point: PointId,
    takes_the_loan_directly: bool,
    sources: BTreeSet<BindingId>,
}

pub struct LoanPath<'b> {
    graph: &'b PointGraph,
    takers: Vec<Taker>,
}

impl<'b> LoanPath<'b> {
    pub fn of(
        loan: LoanId,
        given: impl Iterator<Item = &'b GivenHoldings>,
        (graph, regions): (&'b PointGraph, &ValueRegions),
    ) -> Self {
        let carries = |source| (regions.of_holdings(&Holdings::from(source))).contains(&loan);
        let takers = given.map(|given| Taker {
            binding: given.binding,
            point: given.point,
            takes_the_loan_directly: given.lend_directly(loan),
            sources: (given.held.known().values())
                .filter(|source| carries(*source))
                .map(|source| source.binding())
                .collect(),
        });
        Self {
            graph,
            takers: takers.collect(),
        }
    }

    pub fn through(&self, points: &[PointFacts<'_>]) -> FxHashSet<HeldPoint> {
        let mut reached = FxHashSet::default();
        let mut pending: Vec<HeldPoint> = (self.takers.iter())
            .filter(|taker| taker.takes_the_loan_directly)
            .flat_map(|taker| Self::held_past(&points[taker.point.index()], taker.binding))
            .collect();
        while let Some((value, point)) = pending.pop() {
            if reached.insert((value, point)) {
                let facts = &points[point.index()];
                let held = self.held_after(value, point);
                pending.extend(held.flat_map(|value| Self::held_past(facts, value)));
            }
        }
        reached
    }

    fn held_after(&self, value: BindingId, point: PointId) -> impl Iterator<Item = BindingId> {
        let kept = Some(value).filter(|value| !self.graph.defines(point, *value));
        (self.takers.iter())
            .filter(move |taker| taker.point == point && taker.sources.contains(&value))
            .map(|taker| taker.binding)
            .chain(kept)
    }

    fn held_past(facts: &PointFacts<'_>, value: BindingId) -> impl Iterator<Item = HeldPoint> {
        facts.successors().map(move |next| (value, next))
    }
}
