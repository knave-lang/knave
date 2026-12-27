use super::point_id::PointId;
use super::point_index::PointIndex;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;

pub struct ValueIndex {
    defined: PointIndex<BindingId>,
    used: PointIndex<ValueUse>,
    released: PointIndex<BindingId>,
}

impl ValueIndex {
    pub fn new(
        defined: PointIndex<BindingId>,
        used: PointIndex<ValueUse>,
        released: PointIndex<BindingId>,
    ) -> Self {
        Self {
            defined,
            used,
            released,
        }
    }

    pub fn defines(&self, point: PointId, binding: BindingId) -> bool {
        self.defined.at(point).contains(&binding)
    }

    pub fn releases(&self, point: PointId, binding: BindingId) -> bool {
        self.released.at(point).contains(&binding)
    }

    pub fn used_at(&self, point: PointId) -> impl Iterator<Item = BindingId> + '_ {
        self.used.at(point).iter().map(|used| used.binding)
    }

    pub fn use_at(&self, point: PointId, binding: BindingId) -> Option<Span> {
        (self.used.at(point).iter())
            .find(|used| used.binding == binding)
            .map(|used| used.span)
    }
}
