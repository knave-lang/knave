use super::drop_place::DropPlace;
use super::fill::Fill;
use super::open_values::OpenValues;
use super::path_doubts::PathDoubts;
use super::replaced_values::ReplacedValues;
use super::value_events::{ValueEvent, ValueEvents};
use crate::core::BindingId;
use crate::ownership::loans::point_id::PointId;

#[derive(Default)]
pub struct ValueDrops {
    pub events: ValueEvents,
    pub replaced: ReplacedValues,
    pub open: OpenValues,
    pub doubts: PathDoubts,
    last_stop: Option<PointId>,
}

impl ValueDrops {
    pub fn record_fill(&mut self, fill: Fill) {
        self.events.record_fill(fill.holding_no(&self.replaced));
    }

    pub fn end_scope(&mut self, value: BindingId, at: PointId) {
        self.open.close(value);
        self.events
            .record(value, ValueEvent::Dropped(DropPlace::EndOfScope), at);
    }

    pub fn enter_loop(&mut self) {
        self.open.enter_loop();
        self.doubts.enter();
    }

    pub fn leave_loop(&mut self) {
        self.open.leave_loop();
        self.doubts.leave_loop();
    }

    pub fn repeat_the_loop(&mut self, place: DropPlace, at: PointId) {
        for value in self.open.of_the_innermost_loop() {
            self.events.record(*value, ValueEvent::Dropped(place), at);
        }
    }

    pub fn stop_after(&self, point: PointId) -> bool {
        self.last_stop.is_some_and(|stop| stop > point)
    }

    pub fn stop(&mut self, place: DropPlace, at: PointId) {
        self.last_stop = Some(at);
        for value in self.open.every() {
            self.events.record(*value, ValueEvent::Dropped(place), at);
        }
    }
}
