use rustc_hash::{FxHashMap, FxHashSet};

use super::live_ranges::LiveRanges;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct LiveValues {
    live_before: FxHashMap<BindingId, FxHashSet<PointId>>,
}

impl LiveValues {
    pub fn of(ranges: &LiveRanges<'_>, values: impl IntoIterator<Item = BindingId>) -> Self {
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

#[cfg(test)]
mod tests {
    use super::LiveValues;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::held_value::HeldValue;
    use crate::ownership::loans::live_ranges::LiveRanges;
    use crate::ownership::loans::point_id::PointId;
    use crate::source::{SourceId, Span};

    #[test]
    fn a_value_is_live_from_its_definition_to_its_last_use_and_around_a_loop() {
        let value = BindingId::from_index(7);
        let mut graph = ControlFlowGraph::default();
        let defined = graph.join(&[PointId::ENTRY]);
        graph.define(defined, value);
        let head = graph.join(&[defined]);
        let used = graph.join(&[head]);
        graph.using(
            used,
            HeldValue::of(value),
            Span::new(SourceId::new(0), 0..1),
        );
        let back = graph.join(&[used]);
        graph.link(back, head);
        let after = graph.join(&[back]);
        let live = LiveValues::of(&LiveRanges::of(&graph.finished()), [value]);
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
        let bound = graph.join(&[PointId::ENTRY]);
        graph.define(bound, value);
        let start = graph.join(&[bound]);
        let rebound = graph.join(&[start]);
        graph.define(rebound, value);
        graph.using(
            rebound,
            HeldValue::of(value),
            Span::new(SourceId::new(0), 0..1),
        );
        let live = LiveValues::of(&LiveRanges::of(&graph.finished()), [value]);
        assert!(live.holds_before(rebound, value));
        assert!(live.holds_before(start, value));
    }

    #[test]
    fn a_value_bound_on_one_branch_is_not_live_before_it_is_bound() {
        let value = BindingId::from_index(7);
        let mut graph = ControlFlowGraph::default();
        let decided = graph.join(&[PointId::ENTRY]);
        let bound = graph.join(&[decided]);
        graph.define(bound, value);
        let other = graph.join(&[decided]);
        let joined = graph.join(&[bound, other]);
        graph.using(
            joined,
            HeldValue::of(value),
            Span::new(SourceId::new(0), 0..1),
        );
        let live = LiveValues::of(&LiveRanges::of(&graph.finished()), [value]);
        assert!(live.holds_before(joined, value));
        assert!(!live.holds_before(decided, value));
    }
}
