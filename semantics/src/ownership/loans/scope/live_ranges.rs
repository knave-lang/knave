use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::loans::locals::{RecordedDefinitions, UseKind};
use crate::ownership::loans::pending::PointRange;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

pub struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    uses: FxHashMap<BindingId, Vec<(PointId, UseKind)>>,
    first_definitions: FxHashMap<BindingId, PointId>,
    doubted: FxHashSet<PointId>,
    dead_ends: usize,
}

impl<'g> LiveRanges<'g> {
    const THE_END_OF_THE_BODY: usize = 1;

    pub fn of(graph: &'g PointGraph, doubted: &[PointId]) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses: FxHashMap<BindingId, Vec<(PointId, UseKind)>> = FxHashMap::default();
        let mut first_definitions = FxHashMap::default();
        let mut dead_ends = 0;
        for (point, facts) in graph.points() {
            dead_ends += usize::from(facts.successors().next().is_none());
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in facts.uses() {
                (uses.entry(used.value.binding()).or_default()).push((point, used.kind));
            }
            for defined in graph.defined_values(point) {
                first_definitions.entry(defined).or_insert(point);
            }
        }
        Self {
            graph,
            predecessors,
            uses,
            first_definitions,
            doubted: doubted.iter().copied().collect(),
            dead_ends,
        }
    }

    pub fn graph(&self) -> &'g PointGraph {
        self.graph
    }

    pub fn before_reads_of(&self, value: BindingId) -> FxHashSet<PointId> {
        let mut live = self.live_before_taking(self.points_of(value, UseKind::Read), value);
        live.extend(self.live_before_dropping(self.points_of(value, UseKind::Dropped), value));
        live
    }

    pub fn live_before_dropping(
        &self,
        dropped_at: impl Iterator<Item = PointId>,
        value: BindingId,
    ) -> FxHashSet<PointId> {
        self.back_from(dropped_at, |point| {
            !self.doubted.contains(&point)
                && !self.graph.defines(point, value)
                && self.is_bound_at(point, value)
        })
    }

    pub fn leading_to_the_end_of(&self, range: PointRange) -> FxHashSet<PointId> {
        if range.is_on_every_path() || self.dead_ends <= Self::THE_END_OF_THE_BODY {
            return range.points().collect();
        }
        self.back_from(std::iter::once(range.last()), |point| range.contains(point))
    }

    pub fn live_before_taking(
        &self,
        taken_at: impl Iterator<Item = PointId>,
        value: BindingId,
    ) -> FxHashSet<PointId> {
        self.back_from(taken_at, |point| {
            !self.graph.defines(point, value) && self.is_bound_at(point, value)
        })
    }

    pub fn before_uses_across_replacements(
        &self,
        value: BindingId,
        definitions: &RecordedDefinitions,
    ) -> FxHashSet<PointId> {
        let used = self.uses_of(value).map(|(point, _)| point);
        let taken_at = used.chain(definitions.replacements_of(value));
        self.back_from(taken_at, |point| !self.graph.defines(point, value))
    }

    fn points_of(&self, value: BindingId, kind: UseKind) -> impl Iterator<Item = PointId> + '_ {
        (self.uses_of(value))
            .filter(move |(_, used)| *used == kind)
            .map(|(point, _)| point)
    }

    fn uses_of(&self, value: BindingId) -> impl Iterator<Item = (PointId, UseKind)> + '_ {
        self.uses.get(&value).into_iter().flatten().copied()
    }

    fn back_from(
        &self,
        taken_at: impl Iterator<Item = PointId>,
        keeps: impl Fn(PointId) -> bool,
    ) -> FxHashSet<PointId> {
        let mut live: FxHashSet<PointId> = taken_at.collect();
        let mut waiting: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = waiting.pop() {
            for before in &self.predecessors[point.index()] {
                if keeps(*before) && live.insert(*before) {
                    waiting.push(*before);
                }
            }
        }
        live
    }

    fn is_bound_at(&self, point: PointId, value: BindingId) -> bool {
        (self.first_definitions.get(&value)).is_none_or(|first| *first < point)
    }
}
