use rustc_hash::FxHashSet;

use super::fill::Fill;
use crate::core::BindingId;
use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ValueEvent {
    Emptied,
    Dropped,
}

#[derive(Default)]
pub struct ValueEvents {
    fills: Vec<Fill>,
    events: Vec<(BindingId, ValueEvent, PointId)>,
    doubted: Vec<PointId>,
}

impl ValueEvents {
    pub fn record(&mut self, value: BindingId, event: ValueEvent, at: PointId) {
        self.events.push((value, event, at));
    }

    pub fn record_fill(&mut self, fill: Fill) {
        self.fills.push(fill);
    }

    pub fn doubt(&mut self, at: PointId) {
        self.doubted.push(at);
    }

    pub fn dropped_values(&self) -> FxHashSet<BindingId> {
        self.points_of(ValueEvent::Dropped)
            .map(|(value, _)| value)
            .collect()
    }

    pub fn points_of(&self, event: ValueEvent) -> impl Iterator<Item = (BindingId, PointId)> + '_ {
        (self.events.iter())
            .filter(move |(_, kind, _)| *kind == event)
            .map(|(value, _, point)| (*value, *point))
    }

    pub fn doubted(&self) -> &[PointId] {
        &self.doubted
    }

    pub fn fills(&self) -> impl Iterator<Item = &Fill> {
        self.fills.iter()
    }
}
