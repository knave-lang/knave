use super::point_id::PointId;
use super::point_index::PointIndex;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;

pub struct ValueIndex {
    pub(super) defined: PointIndex<BindingId>,
    pub(super) used: PointIndex<ValueUse>,
    pub(super) released: PointIndex<BindingId>,
    pub(super) dropped: PointIndex<BindingId>,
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
        self.dropped.at(point).iter().copied()
    }

    pub fn drops(&self, binding: BindingId) -> bool {
        (0..self.dropped.points())
            .any(|point| self.dropped.at(PointId::new(point)).contains(&binding))
    }

    pub fn use_at(&self, point: PointId, binding: BindingId) -> Option<Span> {
        (self.used.at(point).iter())
            .find(|used| used.binding == binding)
            .map(|used| used.span)
    }
}
