use std::ops::Range;

use rustc_hash::{FxHashMap, FxHashSet};

use super::fill::Fill;
use super::value_events::ValueEvents;
use crate::core::BindingId;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scope::{BackwardFacts, ForwardFacts, PointTransfer};

#[derive(Default)]
pub struct DropRanges<'e> {
    fills: DroppedFills<'e>,
    kept: ForwardFacts,
    awaited: BackwardFacts,
}

#[derive(Default)]
struct DroppedFills<'e> {
    fills: Vec<&'e Fill>,
    of_values: FxHashMap<BindingId, Range<usize>>,
}

impl<'e> DropRanges<'e> {
    pub fn of(graph: &PointGraph, events: &'e ValueEvents) -> Self {
        let fills = DroppedFills::among(graph, events);
        if fills.fills.is_empty() {
            return Self::default();
        }
        let count = fills.fills.len();
        Self {
            kept: ForwardFacts::solved(graph, count, &fills.kept_between(events)),
            awaited: BackwardFacts::solved(graph, count, &fills.awaited_between(events)),
            fills,
        }
    }

    pub fn fills(&self) -> impl Iterator<Item = &'e Fill> + '_ {
        self.fills.fills.iter().copied()
    }

    pub fn value_dropped_after(&self, point: PointId, fill: usize) -> Option<BindingId> {
        let is_dropped =
            self.kept.hold_entering(point, fill) && self.awaited.hold_entering(point, fill);
        is_dropped.then(|| self.fills.fills[fill].value())
    }
}

impl<'e> DroppedFills<'e> {
    fn among(graph: &PointGraph, events: &'e ValueEvents) -> Self {
        let dropped: FxHashSet<BindingId> =
            (events.dropped().iter().map(|(value, _, _)| *value)).collect();
        if dropped.is_empty() {
            return Self::default();
        }
        let reached = graph.reachable_from(PointId::ENTRY);
        let mut fills: Vec<&Fill> = (events.fills().iter())
            .filter(|fill| dropped.contains(&fill.value()) && reached.contains(&fill.at()))
            .collect();
        fills.sort_by_key(|fill| fill.value());
        let mut of_values: FxHashMap<BindingId, Range<usize>> = FxHashMap::default();
        for (index, fill) in fills.iter().enumerate() {
            of_values.entry(fill.value()).or_insert(index..index).end = index + 1;
        }
        Self { fills, of_values }
    }

    fn kept_between(&self, events: &ValueEvents) -> PointTransfer {
        let mut transfer = self.ended_by(events);
        for (index, fill) in self.fills.iter().enumerate() {
            transfer.start(fill.at(), index..index + 1);
        }
        for doubted in events.doubted() {
            transfer.end(*doubted, 0..self.fills.len());
        }
        transfer
    }

    fn awaited_between(&self, events: &ValueEvents) -> PointTransfer {
        let mut transfer = self.ended_by(events);
        let emptied: FxHashSet<_> = events.emptied().iter().copied().collect();
        let dropped = events
            .dropped()
            .iter()
            .map(|(value, point, _)| (*value, *point));
        for (value, point) in dropped.filter(|dropped| !emptied.contains(dropped)) {
            if let Some(fills) = self.of_values.get(&value) {
                transfer.start(point, fills.clone());
            }
        }
        transfer
    }

    fn ended_by(&self, events: &ValueEvents) -> PointTransfer {
        let mut transfer = PointTransfer::of(self.fills.len());
        let replaced = (self.fills.iter())
            .filter(|fill| fill.replaces_the_value())
            .map(|fill| (fill.value(), fill.at()));
        for (value, point) in events.emptied().iter().copied().chain(replaced) {
            if let Some(fills) = self.of_values.get(&value) {
                transfer.end(point, fills.clone());
            }
        }
        transfer
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use rustc_hash::FxHashSet;

    use super::DropRanges;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::destructors::ReadSlots;
    use crate::ownership::loans::drops::drop_place::DropPlace;
    use crate::ownership::loans::drops::fill::Fill;
    use crate::ownership::loans::drops::value_events::{ValueEvent, ValueEvents};
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::point_id::PointId;

    struct DropFixture {
        graph: ControlFlowGraph,
        events: ValueEvents,
    }

    impl DropFixture {
        const HELD: u32 = 7;

        fn held() -> BindingId {
            BindingId::from_index(Self::HELD)
        }

        fn nothing() -> (Holdings, Rc<ReadSlots>) {
            (Holdings::default(), Rc::default())
        }

        fn filled_at_the_entry() -> Self {
            let mut fixture = Self {
                graph: ControlFlowGraph::default(),
                events: ValueEvents::default(),
            };
            fixture.fill(Fill::whole(Self::held(), PointId::ENTRY, Self::nothing()));
            fixture
        }

        fn fill(&mut self, fill: Fill) {
            self.events.record_fill(fill);
        }

        fn point_after(&mut self, before: &[PointId]) -> PointId {
            self.graph.join(before)
        }

        fn emptied_after(&mut self, before: &[PointId]) -> PointId {
            let point = self.point_after(before);
            self.events.record(Self::held(), ValueEvent::Emptied, point);
            point
        }

        fn dropped_after(&mut self, before: &[PointId]) -> PointId {
            let point = self.point_after(before);
            self.drop_value(Self::held(), point);
            point
        }

        fn drop_value(&mut self, value: BindingId, at: PointId) {
            let dropped = ValueEvent::Dropped(DropPlace::EndOfScope);
            self.events.record(value, dropped, at);
        }

        fn ranges(self) -> Vec<FxHashSet<PointId>> {
            let graph = self.graph.finished();
            let ranges = DropRanges::of(&graph, &self.events);
            (0..ranges.fills().count())
                .map(|fill| {
                    (graph.points().map(|(point, _)| point))
                        .filter(|point| ranges.value_dropped_after(*point, fill).is_some())
                        .collect()
                })
                .collect()
        }
    }

    #[test]
    fn a_fill_lasts_from_the_point_after_it_to_the_drop() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let between = fixture.point_after(&[PointId::ENTRY]);
        let dropped = fixture.dropped_after(&[between]);
        fixture.point_after(&[dropped]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([between, dropped])]);
    }

    #[test]
    fn a_fill_taken_on_every_path_is_never_dropped() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.emptied_after(&[PointId::ENTRY]);
        let after = fixture.point_after(&[taken]);
        fixture.dropped_after(&[after]);
        assert_eq!(fixture.ranges(), [FxHashSet::default()]);
    }

    #[test]
    fn a_fill_taken_on_one_path_is_dropped_where_the_paths_join() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.emptied_after(&[PointId::ENTRY]);
        let kept = fixture.point_after(&[PointId::ENTRY]);
        let joined = fixture.dropped_after(&[taken, kept]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([kept, joined])]);
    }

    #[test]
    fn a_fill_taken_at_its_drop_point_is_not_dropped_there() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.emptied_after(&[PointId::ENTRY]);
        fixture.drop_value(DropFixture::held(), taken);
        assert_eq!(fixture.ranges(), [FxHashSet::default()]);
    }

    #[test]
    fn a_whole_fill_ends_the_fill_before_it() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let refilled = fixture.dropped_after(&[PointId::ENTRY]);
        fixture.fill(Fill::whole(
            DropFixture::held(),
            refilled,
            DropFixture::nothing(),
        ));
        let dropped = fixture.dropped_after(&[refilled]);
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
            DropFixture::nothing(),
        ));
        let dropped = fixture.dropped_after(&[written]);
        assert_eq!(
            fixture.ranges(),
            [
                FxHashSet::from_iter([written, dropped]),
                FxHashSet::from_iter([dropped])
            ]
        );
    }

    #[test]
    fn a_fill_is_not_dropped_after_a_doubted_point() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let doubted = fixture.point_after(&[PointId::ENTRY]);
        fixture.events.doubt(doubted);
        fixture.dropped_after(&[doubted]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([doubted])]);
    }

    #[test]
    fn a_fill_that_no_path_reaches_has_no_range() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let dropped = fixture.dropped_after(&[PointId::ENTRY]);
        let unreached = fixture.point_after(&[]);
        let held = DropFixture::held();
        fixture.fill(Fill::whole(held, unreached, DropFixture::nothing()));
        fixture.dropped_after(&[unreached]);
        assert_eq!(fixture.ranges(), [FxHashSet::from_iter([dropped])]);
    }

    #[test]
    fn a_fill_of_a_value_that_is_never_dropped_has_no_range() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let taken = fixture.emptied_after(&[PointId::ENTRY]);
        let other = BindingId::from_index(DropFixture::HELD - 1);
        fixture.drop_value(other, taken);
        assert!(fixture.ranges().is_empty());
    }

    #[test]
    fn the_events_of_one_value_leave_the_fills_of_another() {
        let mut fixture = DropFixture::filled_at_the_entry();
        let other = BindingId::from_index(DropFixture::HELD - 1);
        let entry = PointId::ENTRY;
        fixture.fill(Fill::whole(other, entry, DropFixture::nothing()));
        let taken = fixture.emptied_after(&[entry]);
        let dropped = fixture.dropped_after(&[taken]);
        fixture.drop_value(other, dropped);
        let of_the_other = FxHashSet::from_iter([taken, dropped]);
        assert_eq!(fixture.ranges(), [of_the_other, FxHashSet::default()]);
    }
}
