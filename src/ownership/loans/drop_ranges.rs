use rustc_hash::FxHashSet;

use super::fill::Fill;
use super::point_graph::PointGraph;
use super::point_id::PointId;
use super::value_events::{ValueEvent, ValueEvents};
use crate::core::BindingId;

pub struct DropRange<'e> {
    pub fill: &'e Fill,
    pub points: FxHashSet<PointId>,
}

pub struct DropRanges<'g> {
    graph: &'g PointGraph,
    events: &'g ValueEvents,
    predecessors: Vec<Vec<PointId>>,
}

impl<'g> DropRanges<'g> {
    pub fn of(graph: &'g PointGraph, events: &'g ValueEvents) -> Vec<DropRange<'g>> {
        let dropped = events.dropped_values();
        if dropped.is_empty() {
            return Vec::new();
        }
        let ranges = Self {
            graph,
            events,
            predecessors: Self::predecessors(graph),
        };
        dropped
            .into_iter()
            .flat_map(|value| ranges.of_value(value))
            .collect()
    }

    fn predecessors(graph: &PointGraph) -> Vec<Vec<PointId>> {
        let mut predecessors: Vec<Vec<PointId>> = graph.points().map(|_| Vec::new()).collect();
        for (point, facts) in graph.points() {
            for successor in facts.successors() {
                predecessors[successor.index()].push(point);
            }
        }
        predecessors
    }

    fn of_value(&self, value: BindingId) -> Vec<DropRange<'g>> {
        let emptied = self.events.points_of(value, ValueEvent::Emptied);
        let dropped = &self.events.points_of(value, ValueEvent::Dropped) - &emptied;
        let mut ended = emptied;
        let replacing = self.events.fills_of(value);
        ended.extend(
            replacing
                .filter(|fill| fill.replaces_the_value())
                .map(Fill::at),
        );
        self.events
            .fills_of(value)
            .map(|fill| {
                let kept = self.kept_after(fill, &ended);
                let points = self.before_drops(&dropped, fill, &kept);
                DropRange { fill, points }
            })
            .collect()
    }

    fn kept_after(&self, fill: &Fill, ended: &FxHashSet<PointId>) -> FxHashSet<PointId> {
        let mut kept = FxHashSet::default();
        let mut pending = vec![fill.at()];
        while let Some(point) = pending.pop() {
            for after in self.graph.successors(point) {
                if !ended.contains(&after) && kept.insert(after) {
                    pending.push(after);
                }
            }
        }
        kept
    }

    fn before_drops(
        &self,
        dropped: &FxHashSet<PointId>,
        fill: &Fill,
        kept: &FxHashSet<PointId>,
    ) -> FxHashSet<PointId> {
        let mut live: FxHashSet<PointId> = (dropped.iter().copied())
            .filter(|point| self.follows(*point, fill, kept))
            .collect();
        let mut pending: Vec<PointId> = live.iter().copied().collect();
        while let Some(point) = pending.pop() {
            for before in &self.predecessors[point.index()] {
                if kept.contains(before) && live.insert(*before) {
                    pending.push(*before);
                }
            }
        }
        live
    }

    fn follows(&self, point: PointId, fill: &Fill, kept: &FxHashSet<PointId>) -> bool {
        self.predecessors[point.index()]
            .iter()
            .any(|before| *before == fill.at() || kept.contains(before))
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::DropRanges;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::fill::Fill;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::value_events::{ValueEvent, ValueEvents};

    struct DropFixture {
        graph: ControlFlowGraph,
        events: ValueEvents,
    }

    impl DropFixture {
        const HELD: u32 = 7;

        fn held() -> BindingId {
            BindingId::from_index(Self::HELD)
        }

        fn filled_at_the_entry() -> Self {
            let mut fixture = Self {
                graph: ControlFlowGraph::default(),
                events: ValueEvents::default(),
            };
            fixture.fill(Fill::whole(
                Self::held(),
                PointId::ENTRY,
                Holdings::default(),
            ));
            fixture
        }

        fn fill(&mut self, fill: Fill) {
            self.events.record_fill(fill);
        }

        fn point_after(&mut self, before: &[PointId]) -> PointId {
            self.graph.join(before)
        }

        fn point_with(&mut self, event: ValueEvent, before: &[PointId]) -> PointId {
            let point = self.point_after(before);
            self.events.record(Self::held(), event, point);
            point
        }

        fn ranges(self) -> Vec<FxHashSet<PointId>> {
            DropRanges::of(&self.graph.finished(), &self.events)
                .into_iter()
                .map(|range| range.points)
                .collect()
        }
    }

    #[test]
    fn a_fill_lasts_from_the_point_after_it_to_the_drop() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let between = fixture.point_after(&[PointId::ENTRY]);
        let dropped = fixture.point_with(ValueEvent::Dropped, &[between]);
        fixture.point_after(&[dropped]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([between, dropped])]);
    }

    #[test]
    fn a_fill_taken_on_every_path_is_never_dropped() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.point_with(ValueEvent::Emptied, &[PointId::ENTRY]);
        let after = fixture.point_after(&[taken]);
        fixture.point_with(ValueEvent::Dropped, &[after]);
        assert_eq!(fixture.ranges(), [FxHashSet::default()]);
    }

    #[test]
    fn a_fill_taken_on_one_path_is_dropped_where_the_paths_join() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.point_with(ValueEvent::Emptied, &[PointId::ENTRY]);
        let kept = fixture.point_after(&[PointId::ENTRY]);
        let joined = fixture.point_with(ValueEvent::Dropped, &[taken, kept]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([kept, joined])]);
    }

    #[test]
    fn a_fill_taken_at_its_drop_point_is_not_dropped_there() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.point_with(ValueEvent::Emptied, &[PointId::ENTRY]);
        fixture
            .events
            .record(DropFixture::held(), ValueEvent::Dropped, taken);
        assert_eq!(fixture.ranges(), [FxHashSet::default()]);
    }

    #[test]
    fn a_whole_fill_ends_the_fill_before_it() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let refilled = fixture.point_with(ValueEvent::Dropped, &[PointId::ENTRY]);
        fixture.fill(Fill::whole(
            DropFixture::held(),
            refilled,
            Holdings::default(),
        ));
        let dropped = fixture.point_with(ValueEvent::Dropped, &[refilled]);
        assert_eq!(
            fixture.ranges(),
            [
                FxHashSet::from_iter([refilled]),
                FxHashSet::from_iter([dropped])
            ]
        );
    }

    #[test]
    fn a_partial_fill_leaves_the_fill_before_it() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let written = fixture.point_after(&[PointId::ENTRY]);
        fixture.fill(Fill::part(
            DropFixture::held(),
            written,
            Holdings::default(),
        ));
        let dropped = fixture.point_with(ValueEvent::Dropped, &[written]);
        assert_eq!(
            fixture.ranges(),
            [
                FxHashSet::from_iter([written, dropped]),
                FxHashSet::from_iter([dropped])
            ]
        );
    }
}
