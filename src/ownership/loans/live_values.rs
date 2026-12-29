use rustc_hash::{FxHashMap, FxHashSet};

use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::value_use::UseRole;
use crate::core::BindingId;

pub struct LiveValues {
    before_a_direct_use: PointsOfValues,
    before_an_enclosed_use: PointsOfValues,
    before_a_drop: PointsOfValues,
}

impl LiveValues {
    pub fn of(graph: &PointGraph, values: impl IntoIterator<Item = BindingId>) -> Self {
        let ranges = LiveRanges::of(graph);
        let values: FxHashSet<BindingId> = values.into_iter().collect();
        Self {
            before_a_direct_use: ranges.before_each(&values, &ranges.direct_uses),
            before_an_enclosed_use: ranges.before_each(&values, &ranges.enclosed_uses),
            before_a_drop: (values.iter())
                .filter_map(|value| Some((*value, ranges.before_a_drop(*value)?)))
                .collect(),
        }
    }

    pub fn is_used_after(&self, point: PointId, value: BindingId) -> bool {
        self.is_directly_used_after(point, value)
            || Self::include(&self.before_an_enclosed_use, point, value)
    }

    pub fn is_directly_used_after(&self, point: PointId, value: BindingId) -> bool {
        Self::include(&self.before_a_direct_use, point, value)
    }

    pub fn is_dropped_after(&self, point: PointId, value: BindingId) -> bool {
        Self::include(&self.before_a_drop, point, value)
    }

    fn include(live: &PointsOfValues, point: PointId, value: BindingId) -> bool {
        live.get(&value)
            .is_some_and(|points| points.contains(&point))
    }
}

type PointsOfValues = FxHashMap<BindingId, FxHashSet<PointId>>;

type PointsByValue = FxHashMap<BindingId, Vec<PointId>>;

struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    direct_uses: PointsByValue,
    enclosed_uses: PointsByValue,
    drops: PointsByValue,
}

impl<'g> LiveRanges<'g> {
    fn of(graph: &'g PointGraph) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut direct_uses = PointsByValue::default();
        let mut enclosed_uses = PointsByValue::default();
        let mut drops = PointsByValue::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in graph.values().used_at(point) {
                let uses = match used.role {
                    UseRole::Direct => &mut direct_uses,
                    UseRole::Enclosed => &mut enclosed_uses,
                };
                uses.entry(used.binding).or_default().push(point);
            }
            for dropped in graph.drops().at(point) {
                drops.entry(dropped).or_default().push(point);
            }
        }
        Self {
            graph,
            predecessors,
            direct_uses,
            enclosed_uses,
            drops,
        }
    }

    fn before_each(&self, values: &FxHashSet<BindingId>, uses: &PointsByValue) -> PointsOfValues {
        (values.iter())
            .filter_map(|value| Some((*value, self.before(*value, uses.get(value)?))))
            .collect()
    }

    fn before_a_drop(&self, value: BindingId) -> Option<FxHashSet<PointId>> {
        let mut live = self.before(value, self.drops.get(&value)?);
        let owned = self.owned(value);
        live.retain(|point| owned.contains(point));
        Some(live)
    }

    fn before(&self, value: BindingId, ends: &[PointId]) -> FxHashSet<PointId> {
        let values = self.graph.values();
        let mut live: FxHashSet<PointId> = ends.iter().copied().collect();
        let mut pending: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = pending.pop() {
            for before in &self.predecessors[point.index()] {
                if !values.defines(*before, value) && live.insert(*before) {
                    pending.push(*before);
                }
            }
        }
        live
    }

    fn owned(&self, value: BindingId) -> FxHashSet<PointId> {
        let values = self.graph.values();
        let mut owned = FxHashSet::default();
        let mut pending: Vec<PointId> = (self.graph.points())
            .map(|(point, _)| point)
            .filter(|point| values.defines(*point, value))
            .collect();
        while let Some(point) = pending.pop() {
            for after in self.graph.successors(point) {
                if owned.insert(after) && !values.releases(after, value) {
                    pending.push(after);
                }
            }
        }
        owned
    }
}

#[cfg(test)]
mod tests {
    use super::LiveValues;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::opaque_holder::OpaqueHolder;
    use crate::ownership::loans::point_id::PointId;
    use crate::source::{SourceId, Span};
    use crate::types::HiddenValues;

    #[test]
    fn a_value_is_live_from_its_definition_to_its_last_use_and_around_a_loop() {
        let value = BindingId::from_index(7);
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        graph.values().define(defined, value);
        let head = graph.join(&[defined]);
        let used = graph.join(&[head]);
        graph
            .values()
            .using(used, value, Span::new(SourceId::new(0), 0..1));
        let back = graph.join(&[used]);
        graph.link(back, head);
        let after = graph.join(&[back]);
        let live = LiveValues::of(&graph.finished(), [value]);
        assert!(!live.is_used_after(defined, value));
        assert!(live.is_used_after(head, value));
        assert!(live.is_used_after(used, value));
        assert!(live.is_used_after(back, value));
        assert!(!live.is_used_after(after, value));
        assert!(!live.is_used_after(head, BindingId::from_index(8)));
    }

    #[test]
    fn a_value_defined_and_used_at_one_point_is_live_before_it() {
        let value = BindingId::from_index(7);
        let mut graph = ControlFlowGraph::default();
        let start = graph.join(&[PointId::ENTRY]);
        let rebound = graph.join(&[start]);
        graph.values().define(rebound, value);
        graph
            .values()
            .using(rebound, value, Span::new(SourceId::new(0), 0..1));
        let live = LiveValues::of(&graph.finished(), [value]);
        assert!(live.is_used_after(rebound, value));
        assert!(live.is_used_after(start, value));
    }

    #[test]
    fn a_dropped_value_is_live_until_its_drop_unless_it_moved_before() {
        let (kept, moved) = (BindingId::from_index(7), BindingId::from_index(8));
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        let released = graph.join(&[defined]);
        let after = graph.join(&[released]);
        let end = graph.join(&[after]);
        for value in [kept, moved] {
            graph.values().define(defined, value);
            graph
                .values()
                .drop_at(end, OpaqueHolder::new(value, HiddenValues::Closures));
        }
        graph.values().release(released, moved);
        let live = LiveValues::of(&graph.finished(), [kept, moved]);
        assert!(!live.is_dropped_after(defined, kept));
        assert!(live.is_dropped_after(after, kept) && live.is_dropped_after(end, kept));
        assert!(live.is_dropped_after(released, moved));
        assert!(!live.is_dropped_after(after, moved) && !live.is_dropped_after(end, moved));
    }
}
