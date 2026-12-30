use super::drop_place::DropPlace;
use super::fill::Fill;
use crate::core::BindingId;
use crate::ownership::loans::point_id::PointId;

#[derive(Clone, Copy)]
pub enum ValueEvent {
    Emptied,
    Dropped(DropPlace),
}

#[derive(Default)]
pub struct ValueEvents {
    fills: Vec<Fill>,
    emptied: Vec<(BindingId, PointId)>,
    dropped: Vec<(BindingId, PointId, DropPlace)>,
    doubted: Vec<PointId>,
}

impl ValueEvents {
    pub fn record(&mut self, value: BindingId, event: ValueEvent, at: PointId) {
        match event {
            ValueEvent::Emptied => self.emptied.push((value, at)),
            ValueEvent::Dropped(place) => self.dropped.push((value, at, place)),
        }
    }

    pub fn record_fill(&mut self, fill: Fill) {
        self.fills.push(fill);
    }

    pub fn doubt(&mut self, at: PointId) {
        self.doubted.push(at);
    }

    pub(super) fn dropped(&self) -> &[(BindingId, PointId, DropPlace)] {
        &self.dropped
    }

    pub(super) fn emptied(&self) -> &[(BindingId, PointId)] {
        &self.emptied
    }

    pub(super) fn doubted(&self) -> &[PointId] {
        &self.doubted
    }

    pub(super) fn fills(&self) -> &[Fill] {
        &self.fills
    }
}
