use super::opaque_holder::OpaqueHolder;
use super::point_id::PointId;
use super::point_index::PointIndex;
use crate::core::BindingId;
use crate::types::HiddenValues;

pub struct HolderDrops {
    dropped: PointIndex<OpaqueHolder>,
}

impl HolderDrops {
    pub fn new(dropped: PointIndex<OpaqueHolder>) -> Self {
        Self { dropped }
    }

    pub fn at(&self, point: PointId) -> impl Iterator<Item = BindingId> + '_ {
        self.dropped.at(point).iter().map(OpaqueHolder::binding)
    }

    pub fn hidden_until_the_drop_of(&self, binding: BindingId) -> Option<HiddenValues> {
        (0..self.dropped.points())
            .flat_map(|point| self.dropped.at(PointId::new(point)))
            .find(|dropped| dropped.binding() == binding)
            .map(OpaqueHolder::hidden)
    }
}
