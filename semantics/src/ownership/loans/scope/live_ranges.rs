use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::loans::locals::RecordedDefinitions;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::value_use::UseKind;

pub struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    uses: FxHashMap<BindingId, Vec<(PointId, UseKind)>>,
    first_definitions: FxHashMap<BindingId, PointId>,
}

impl<'g> LiveRanges<'g> {
    pub fn of(graph: &'g PointGraph) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses: FxHashMap<BindingId, Vec<(PointId, UseKind)>> = FxHashMap::default();
        let mut first_definitions = FxHashMap::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in graph.uses(point) {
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
        }
    }

    pub fn graph(&self) -> &'g PointGraph {
        self.graph
    }

    pub fn before_reads_of(&self, value: BindingId) -> FxHashSet<PointId> {
        let reads = (self.uses_of(value))
            .filter(|(_, kind)| *kind == UseKind::Read)
            .map(|(point, _)| point);
        self.before(reads, value)
    }

    pub fn before(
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
