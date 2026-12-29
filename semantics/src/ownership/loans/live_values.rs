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
                .map(|value| (value, ranges.before_uses_of(value)))
                .collect(),
        }
    }

    pub fn holds_before(&self, point: PointId, value: BindingId) -> bool {
        self.live_before
            .get(&value)
            .is_some_and(|points| points.contains(&point))
    }
}

struct LiveRanges<'g> {
    graph: &'g PointGraph,
    predecessors: Vec<Vec<PointId>>,
    uses: FxHashMap<BindingId, Vec<PointId>>,
}

impl<'g> LiveRanges<'g> {
    fn of(graph: &'g PointGraph) -> Self {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        let mut uses: FxHashMap<BindingId, Vec<PointId>> = FxHashMap::default();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
            for used in graph.used_values(point) {
                uses.entry(used).or_default().push(point);
            }
        }
        Self {
            graph,
            predecessors,
            uses,
        }
    }

    fn before_uses_of(&self, value: BindingId) -> FxHashSet<PointId> {
        let mut live: FxHashSet<PointId> = self
            .uses
            .get(&value)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let mut pending: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = pending.pop() {
            for before in &self.predecessors[point.index()] {
                if !self.graph.defines(*before, value) && live.insert(*before) {
                    pending.push(*before);
                }
            }
        }
        live
    }
}

#[cfg(test)]
mod tests {
    use super::LiveValues;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::value_use::ValueUse;
    use crate::ownership::loans::value_write::ValueWrite;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_value_is_live_from_its_definition_to_its_last_use_and_around_a_loop() {
        let value = BindingId::from_index(7);
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        graph.write(defined, ValueWrite::bound(value, Holdings::default()));
        let head = graph.join(&[defined]);
        let used = graph.join(&[head]);
        graph.using(
            used,
            ValueUse::named(value, Span::new(SourceId::new(0), 0..1)),
        );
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
        graph.write(rebound, ValueWrite::bound(value, Holdings::default()));
        graph.using(
            rebound,
            ValueUse::named(value, Span::new(SourceId::new(0), 0..1)),
        );
        let live = LiveValues::of(&graph.finished(), [value]);
        assert!(live.holds_before(rebound, value));
        assert!(live.holds_before(start, value));
    }
}
