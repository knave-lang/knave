use rustc_hash::{FxHashMap, FxHashSet};

use super::point_graph::PointGraph;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    uses: FxHashMap<BindingId, Vec<PointId>>,
    first_definitions: FxHashMap<BindingId, PointId>,
}

impl<'g> LiveRanges<'g> {
    pub fn of(graph: &'g PointGraph) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses: FxHashMap<BindingId, Vec<PointId>> = FxHashMap::default();
        let mut first_definitions = FxHashMap::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in graph.used_values(point) {
                uses.entry(used.binding()).or_default().push(point);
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

    pub fn before_uses_of(&self, value: BindingId) -> FxHashSet<PointId> {
        self.before(self.uses.get(&value).into_iter().flatten().copied(), value)
    }

    pub fn before(
        &self,
        taken_at: impl Iterator<Item = PointId>,
        value: BindingId,
    ) -> FxHashSet<PointId> {
        let mut live: FxHashSet<PointId> = taken_at.collect();
        let mut pending: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = pending.pop() {
            for before in &self.predecessors[point.index()] {
                if self.keeps(*before, value) && live.insert(*before) {
                    pending.push(*before);
                }
            }
        }
        live
    }

    fn keeps(&self, point: PointId, value: BindingId) -> bool {
        !self.graph.defines(point, value) && self.is_bound_at(point, value)
    }

    fn is_bound_at(&self, point: PointId, value: BindingId) -> bool {
        (self.first_definitions.get(&value)).is_none_or(|first| *first < point)
    }
}
