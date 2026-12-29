use rustc_hash::FxHashSet;

use super::fill::Fill;
use super::point_id::PointId;
use crate::core::BindingId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueEvent {
    Emptied,
    Dropped,
}

#[derive(Default)]
pub struct ValueEvents {
    fills: Vec<Fill>,
    events: Vec<(BindingId, ValueEvent, PointId)>,
}

impl ValueEvents {
    pub fn record(&mut self, value: BindingId, event: ValueEvent, at: PointId) {
        self.events.push((value, event, at));
    }

    pub fn record_fill(&mut self, fill: Fill) {
        self.fills.push(fill);
    }

    pub fn dropped_values(&self) -> FxHashSet<BindingId> {
        self.events
            .iter()
            .filter(|(_, event, _)| *event == ValueEvent::Dropped)
            .map(|(value, _, _)| *value)
            .collect()
    }

    pub fn points_of(&self, value: BindingId, event: ValueEvent) -> FxHashSet<PointId> {
        self.events
            .iter()
            .filter(|(of, kind, _)| *of == value && *kind == event)
            .map(|(_, _, point)| *point)
            .collect()
    }

    pub fn fills_of(&self, value: BindingId) -> impl Iterator<Item = &Fill> {
        self.fills.iter().filter(move |fill| fill.value() == value)
    }
}
