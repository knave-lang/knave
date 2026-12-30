use std::collections::BTreeSet;

use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::loan_id::LoanId;
use crate::ownership::loans::point_facts::PointFacts;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_regions::ValueRegions;

pub type HeldPoint = (BindingId, PointId);

struct HoldingValue {
    binding: BindingId,
    sources: BTreeSet<BindingId>,
}

pub struct LoanPath<'b> {
    graph: &'b PointGraph,
    values: Vec<HoldingValue>,
}

impl<'b> LoanPath<'b> {
    pub fn of(
        loan: LoanId,
        holders: impl Iterator<Item = BindingId>,
        (graph, regions): (&'b PointGraph, &ValueRegions),
    ) -> Self {
        let carries = |source| (regions.of_holdings(&Holdings::from(source))).contains(&loan);
        let values = holders.map(|binding| HoldingValue {
            binding,
            sources: (regions.sources(binding))
                .filter(|source| carries(*source))
                .map(|source| source.binding())
                .collect(),
        });
        Self {
            graph,
            values: values.collect(),
        }
    }

    pub fn through(&self, points: &[PointFacts<'_>]) -> FxHashSet<HeldPoint> {
        let mut reached = FxHashSet::default();
        let mut pending: Vec<HeldPoint> = (points.iter())
            .flat_map(|facts| Self::held_past(facts, self.first_held_at(facts)))
            .collect();
        while let Some((value, point)) = pending.pop() {
            if reached.insert((value, point)) {
                let facts = &points[point.index()];
                pending.extend(Self::held_past(facts, self.held_after(value, facts)));
            }
        }
        reached
    }

    fn first_held_at(&self, facts: &PointFacts<'_>) -> impl Iterator<Item = BindingId> {
        (self.values.iter())
            .filter(|value| value.sources.is_empty() && facts.binds(value.binding))
            .map(|value| value.binding)
    }

    fn held_after(
        &self,
        value: BindingId,
        facts: &PointFacts<'_>,
    ) -> impl Iterator<Item = BindingId> {
        let kept = Some(value).filter(|value| !self.graph.defines(facts.point(), *value));
        (self.values.iter())
            .filter(move |taker| taker.sources.contains(&value) && facts.binds(taker.binding))
            .map(|taker| taker.binding)
            .chain(kept)
    }

    fn held_past(
        facts: &PointFacts<'_>,
        held: impl Iterator<Item = BindingId>,
    ) -> impl Iterator<Item = HeldPoint> {
        held.flat_map(|value| facts.successors().map(move |next| (value, next)))
    }
}
