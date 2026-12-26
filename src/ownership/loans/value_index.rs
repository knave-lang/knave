use super::dropped_value::DroppedValue;
use super::point_id::PointId;
use super::point_index::PointIndex;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;
use crate::types::HiddenValues;

pub struct ValueIndex {
    pub(super) defined: PointIndex<BindingId>,
    pub(super) used: PointIndex<ValueUse>,
    pub(super) released: PointIndex<BindingId>,
    pub(super) dropped: PointIndex<DroppedValue>,
}

impl ValueIndex {
    pub fn defines(&self, point: PointId, binding: BindingId) -> bool {
        self.defined.at(point).contains(&binding)
    }

    pub fn releases(&self, point: PointId, binding: BindingId) -> bool {
        self.released.at(point).contains(&binding)
    }

    pub fn used_at(&self, point: PointId) -> impl Iterator<Item = BindingId> + '_ {
        self.used.at(point).iter().map(|used| used.binding)
    }

    pub fn dropped_at(&self, point: PointId) -> impl Iterator<Item = BindingId> + '_ {
        self.dropped.at(point).iter().map(DroppedValue::binding)
    }

    pub fn hidden_until_the_drop_of(&self, binding: BindingId) -> Option<HiddenValues> {
        (0..self.dropped.points())
            .flat_map(|point| self.dropped.at(PointId::new(point)))
            .find(|dropped| dropped.binding() == binding)
            .map(DroppedValue::hidden)
    }

    pub fn use_at(&self, point: PointId, binding: BindingId) -> Option<Span> {
        (self.used.at(point).iter())
            .find(|used| used.binding == binding)
            .map(|used| used.span)
    }
}
