use rustc_hash::{FxHashMap, FxHashSet};

use super::point_graph::PointGraph;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct LiveValues {
    live_before: FxHashMap<BindingId, FxHashSet<PointId>>,
}

impl LiveValues {
    pub fn of(graph: &PointGraph, values: impl IntoIterator<Item = BindingId>) -> Self {
        let ranges = LiveRanges::of(graph);
        let values: FxHashSet<BindingId> = values.into_iter().collect();
        Self {
            live_before: values
                .into_iter()
                .map(|value| (value, ranges.of_value(value)))
                .collect(),
        }
    }

    pub fn holds_before(&self, point: PointId, value: BindingId) -> bool {
        self.live_before
            .get(&value)
            .is_some_and(|points| points.contains(&point))
    }
}

type PointsByValue = FxHashMap<BindingId, Vec<PointId>>;

struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    uses: PointsByValue,
    drops: PointsByValue,
}

impl<'g> LiveRanges<'g> {
    fn of(graph: &'g PointGraph) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses = PointsByValue::default();
        let mut drops = PointsByValue::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in graph.values().used_at(point) {
                uses.entry(used).or_default().push(point);
            }
            for dropped in graph.values().dropped_at(point) {
                drops.entry(dropped).or_default().push(point);
            }
        }
        Self {
            graph,
            predecessors,
            uses,
            drops,
        }
    }

    fn of_value(&self, value: BindingId) -> FxHashSet<PointId> {
        let mut live = self.before(value, self.uses.get(&value));
        if let Some(drops) = self.drops.get(&value) {
            let owned = self.owned(value);
            live.extend(self.before(value, Some(drops)).intersection(&owned));
        }
        live
    }

    fn before(&self, value: BindingId, ends: Option<&Vec<PointId>>) -> FxHashSet<PointId> {
        let values = self.graph.values();
        let mut live: FxHashSet<PointId> = ends.into_iter().flatten().copied().collect();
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
    use crate::ownership::loans::point_id::PointId;
    use crate::source::{SourceId, Span};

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
        assert!(!live.holds_before(defined, value));
        assert!(live.holds_before(head, value));
        assert!(live.holds_before(used, value));
        assert!(live.holds_before(back, value));
        assert!(!live.holds_before(after, value));
        assert!(!live.holds_before(head, BindingId::from_index(8)));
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
        assert!(live.holds_before(rebound, value));
        assert!(live.holds_before(start, value));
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
            graph.values().drop_at(end, value);
        }
        graph.values().release(released, moved);
        let live = LiveValues::of(&graph.finished(), [kept, moved]);
        assert!(!live.holds_before(defined, kept));
        assert!(live.holds_before(after, kept) && live.holds_before(end, kept));
        assert!(live.holds_before(released, moved));
        assert!(!live.holds_before(after, moved) && !live.holds_before(end, moved));
    }
}
