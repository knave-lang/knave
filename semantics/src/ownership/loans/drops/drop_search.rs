use std::ops::ControlFlow;

use rustc_hash::FxHashMap;

use super::drop_place::DropPlace;
use super::value_events::ValueEvents;
use crate::core::BindingId;
use crate::ownership::loans::point_graph::PointGraph;
use crate::ownership::loans::point_id::PointId;

pub(super) struct DropSearch<'b> {
    graph: &'b PointGraph,
    events: &'b ValueEvents,
}

impl<'b> DropSearch<'b> {
    pub(super) fn new(graph: &'b PointGraph, events: &'b ValueEvents) -> Self {
        Self { graph, events }
    }

    pub(super) fn first_from(&self, start: PointId, value: BindingId) -> Option<DropPlace> {
        let ends = self.ends_of(value);
        (self.graph).first_met_from([start], |point| match ends.get(&point) {
            Some(end) => ControlFlow::Break(*end),
            None => ControlFlow::Continue(()),
        })
    }

    fn ends_of(&self, value: BindingId) -> FxHashMap<PointId, Option<DropPlace>> {
        let dropped = (self.events.dropped().iter())
            .filter(|(dropped, _, _)| *dropped == value)
            .map(|(_, point, place)| (*point, Some(*place)));
        let emptied = (self.events.emptied().iter())
            .filter(|(emptied, _)| *emptied == value)
            .map(|(_, point)| (*point, None));
        let doubted = (self.events.doubted().iter()).map(|point| (*point, None));
        dropped.chain(emptied).chain(doubted).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::DropSearch;
    use crate::core::BindingId;
    use crate::ownership::loans::control_flow_graph::ControlFlowGraph;
    use crate::ownership::loans::drops::drop_place::DropPlace;
    use crate::ownership::loans::drops::value_events::{ValueEvent, ValueEvents};
    use crate::ownership::loans::point_id::PointId;
    use crate::source::{SourceId, Span};

    struct PathFixture {
        graph: ControlFlowGraph,
        events: ValueEvents,
        next: PointId,
    }

    impl PathFixture {
        fn value() -> BindingId {
            BindingId::from_index(1)
        }

        fn recur() -> DropPlace {
            DropPlace::Recur(Span::new(SourceId::new(0), 0..1))
        }

        fn dropped_at_the_end_of_its_scope() -> Self {
            let mut graph = ControlFlowGraph::default();
            let next = graph.join(&[PointId::ENTRY]);
            let dropped = graph.join(&[next]);
            let mut events = ValueEvents::default();
            let end = ValueEvent::Dropped(DropPlace::EndOfScope);
            events.record(Self::value(), end, dropped);
            Self {
                graph,
                events,
                next,
            }
        }

        fn drop_by_a_recur(&mut self, value: BindingId, at: PointId) {
            let dropped = ValueEvent::Dropped(Self::recur());
            self.events.record(value, dropped, at);
        }

        fn first_drop(self) -> Option<DropPlace> {
            let graph = self.graph.finished();
            DropSearch::new(&graph, &self.events).first_from(PointId::ENTRY, Self::value())
        }
    }

    #[test]
    fn the_nearest_drop_of_the_value_is_the_first() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        fixture.drop_by_a_recur(PathFixture::value(), fixture.next);
        assert_eq!(fixture.first_drop(), Some(PathFixture::recur()));
    }

    #[test]
    fn a_drop_at_the_start_is_the_first() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        fixture.drop_by_a_recur(PathFixture::value(), PointId::ENTRY);
        assert_eq!(fixture.first_drop(), Some(PathFixture::recur()));
    }

    #[test]
    fn a_drop_of_another_value_is_not_met() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        fixture.drop_by_a_recur(BindingId::from_index(2), fixture.next);
        assert_eq!(fixture.first_drop(), Some(DropPlace::EndOfScope));
    }

    #[test]
    fn no_drop_follows_a_point_that_empties_the_value() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        (fixture.events).record(PathFixture::value(), ValueEvent::Emptied, fixture.next);
        assert_eq!(fixture.first_drop(), None);
    }

    #[test]
    fn a_point_that_empties_another_value_leaves_the_drop() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        (fixture.events).record(BindingId::from_index(2), ValueEvent::Emptied, fixture.next);
        assert_eq!(fixture.first_drop(), Some(DropPlace::EndOfScope));
    }

    #[test]
    fn no_drop_follows_a_doubted_point() {
        let mut fixture = PathFixture::dropped_at_the_end_of_its_scope();
        fixture.events.doubt(fixture.next);
        assert_eq!(fixture.first_drop(), None);
    }
}
