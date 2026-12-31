use rustc_hash::{FxHashMap, FxHashSet};

use super::locals::RecordedDefinitions;
use super::pending::PendingOperands;
use super::point_id::PointId;
use super::scope::LiveRanges;
use crate::core::BindingId;

#[derive(Default)]
pub struct LiveValues {
    live_before: FxHashMap<BindingId, FxHashSet<PointId>>,
}

impl LiveValues {
    pub fn of(
        ranges: &LiveRanges<'_>,
        pending: &PendingOperands,
        values: impl IntoIterator<Item = BindingId>,
    ) -> Self {
        let mut live = Self::live(values, |value| ranges.before_reads_of(value));
        for (value, range) in pending.values() {
            if let Some(points) = live.live_before.get_mut(&value.binding()) {
                points.extend(ranges.leading_to_the_end_of(*range));
            }
        }
        live
    }

    pub fn across_replacements(
        ranges: &LiveRanges<'_>,
        definitions: &RecordedDefinitions,
        values: impl IntoIterator<Item = BindingId>,
    ) -> Self {
        Self::live(values, |value| {
            ranges.before_uses_across_replacements(value, definitions)
        })
    }

    fn live(
        values: impl IntoIterator<Item = BindingId>,
        live_before: impl Fn(BindingId) -> FxHashSet<PointId>,
    ) -> Self {
        let values: FxHashSet<BindingId> = values.into_iter().collect();
        Self {
            live_before: (values.into_iter())
                .map(|value| (value, live_before(value)))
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
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::pending::{PendingOperands, PendingPoints};
    use crate::ownership::loans::point_id::PointId;
    use crate::ownership::loans::scope::LiveRanges;
    use crate::ownership::loans::value_use::ValueUse;
    use crate::source::{SourceId, Span};

    const VALUE: BindingId = BindingId::from_index(7);

    #[derive(Default)]
    struct LiveFixture {
        graph: ControlFlowGraph,
        pending: PendingOperands,
        doubted: Vec<PointId>,
    }

    impl LiveFixture {
        fn defined_after(&mut self, before: PointId) -> PointId {
            let defined = self.joined(&[before]);
            self.graph.define(defined, VALUE);
            defined
        }

        fn read_at(&mut self, point: PointId) {
            let read = ValueUse::read(HeldValue::of(VALUE), Self::span());
            self.graph.using(point, read);
        }

        fn dropped_at(&mut self, point: PointId) {
            let dropped = ValueUse::dropped(HeldValue::of(VALUE), Self::span());
            self.graph.using(point, dropped);
        }

        fn received_at(&mut self, point: PointId) {
            let received = ValueUse::received(HeldValue::of(VALUE), Self::span());
            self.graph.using(point, received);
        }

        fn joined(&mut self, before: &[PointId]) -> PointId {
            self.graph.join(before)
        }

        fn waiting_at_a_stop(waiting: impl Fn(PendingPoints) -> PendingPoints) -> [bool; 2] {
            let mut fixture = Self::default();
            let bound = fixture.defined_after(PointId::ENTRY);
            fixture.read_at(bound);
            let stopped = fixture.joined(&[bound]);
            let other = fixture.joined(&[bound]);
            let call = fixture.joined(&[other]);
            fixture.received_at(call);
            let pending = waiting(PendingPoints::until_the_call(bound, call));
            (fixture.pending).hold(&Holdings::from(HeldValue::of(VALUE)), pending);
            let live = fixture.live();
            assert!(!live.holds_before(PointId::ENTRY, VALUE));
            [other, stopped].map(|point| live.holds_before(point, VALUE))
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..1)
        }

        fn live(self) -> LiveValues {
            LiveValues::of(
                &LiveRanges::of(&self.graph.finished(), &self.doubted),
                &self.pending,
                [VALUE],
            )
        }
    }

    #[test]
    fn a_value_is_live_from_its_definition_to_its_last_use_and_around_a_loop() {
        let mut fixture = LiveFixture::default();
        let defined = fixture.defined_after(PointId::ENTRY);
        let head = fixture.joined(&[defined]);
        let used = fixture.joined(&[head]);
        fixture.read_at(used);
        let back = fixture.joined(&[used]);
        fixture.graph.link(back, head);
        let after = fixture.joined(&[back]);
        let live = fixture.live();
        assert!(!live.holds_before(defined, VALUE));
        assert!(live.holds_before(head, VALUE));
        assert!(live.holds_before(used, VALUE));
        assert!(live.holds_before(back, VALUE));
        assert!(!live.holds_before(after, VALUE));
        assert!(!live.holds_before(head, BindingId::from_index(8)));
    }

    #[test]
    fn a_value_defined_and_used_at_one_point_is_live_before_it() {
        let mut fixture = LiveFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY);
        let start = fixture.joined(&[bound]);
        let rebound = fixture.defined_after(start);
        fixture.read_at(rebound);
        let live = fixture.live();
        assert!(live.holds_before(rebound, VALUE));
        assert!(live.holds_before(start, VALUE));
    }

    #[test]
    fn a_doubt_ends_the_wait_for_a_drop_and_not_for_a_read() {
        let mut dropped = LiveFixture::default();
        let bound = dropped.defined_after(PointId::ENTRY);
        let before = dropped.joined(&[bound]);
        let doubted = dropped.joined(&[before]);
        let end = dropped.joined(&[doubted]);
        dropped.doubted.push(doubted);
        dropped.dropped_at(end);
        let mut read = LiveFixture::default();
        read.defined_after(PointId::ENTRY);
        (0..3).fold(bound, |last, _| read.joined(&[last]));
        read.doubted.push(doubted);
        read.read_at(end);
        let (dropped, read) = (dropped.live(), read.live());
        assert!(dropped.holds_before(end, VALUE));
        assert!(!dropped.holds_before(before, VALUE));
        assert!(read.holds_before(before, VALUE));
    }

    #[test]
    fn a_drop_reaches_back_only_to_the_last_definition() {
        let mut fixture = LiveFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY);
        let between = fixture.joined(&[bound]);
        let rebound = fixture.defined_after(between);
        let after = fixture.joined(&[rebound]);
        let end = fixture.joined(&[after]);
        fixture.dropped_at(end);
        let live = fixture.live();
        assert!(live.holds_before(after, VALUE));
        assert!(!live.holds_before(between, VALUE));
    }

    #[test]
    fn a_value_waits_for_a_call_only_where_a_path_leads_to_it() {
        assert_eq!(
            LiveFixture::waiting_at_a_stop(|pending| pending),
            [true, false]
        );
    }

    #[test]
    fn a_value_that_waits_on_every_path_waits_where_the_path_stops() {
        let waiting = LiveFixture::waiting_at_a_stop(PendingPoints::on_every_path);
        assert_eq!(waiting, [true, true]);
    }

    #[test]
    fn a_value_bound_on_one_branch_is_not_live_before_it_is_bound() {
        let mut fixture = LiveFixture::default();
        let decided = fixture.joined(&[PointId::ENTRY]);
        let bound = fixture.defined_after(decided);
        let other = fixture.joined(&[decided]);
        let joined = fixture.joined(&[bound, other]);
        fixture.read_at(joined);
        let live = fixture.live();
        assert!(live.holds_before(joined, VALUE));
        assert!(!live.holds_before(decided, VALUE));
    }

    #[test]
    fn a_value_read_on_one_branch_is_live_there_and_from_the_join_to_the_call() {
        let mut fixture = LiveFixture::default();
        let bound = fixture.defined_after(PointId::ENTRY);
        let decided = fixture.joined(&[bound]);
        let read = fixture.joined(&[decided]);
        fixture.read_at(read);
        let other = fixture.joined(&[decided]);
        let joined = fixture.joined(&[read, other]);
        let later_operand = fixture.joined(&[joined]);
        let call = fixture.joined(&[later_operand]);
        fixture.received_at(call);
        let pending = PendingPoints::until_the_call(joined, call);
        (fixture.pending).hold(&Holdings::from(HeldValue::of(VALUE)), pending);
        let live = fixture.live();
        assert!(live.holds_before(read, VALUE));
        assert!(!live.holds_before(other, VALUE));
        assert!(live.holds_before(later_operand, VALUE));
        assert!(live.holds_before(call, VALUE));
    }
}
