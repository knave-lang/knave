use super::holder_drops::HolderDrops;
use super::opaque_holder::OpaqueHolder;
use super::point_id::PointId;
use super::point_lists::PointLists;
use super::value_index::ValueIndex;
use super::value_use::{UseRole, ValueUse};
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub struct ValueEvents {
    defined: PointLists<BindingId>,
    used: PointLists<ValueUse>,
    released: PointLists<BindingId>,
    dropped: PointLists<OpaqueHolder>,
}

impl ValueEvents {
    pub fn define(&mut self, point: PointId, binding: BindingId) {
        self.defined.push(point, binding);
    }

    pub fn using(&mut self, point: PointId, binding: BindingId, span: Span) {
        let role = UseRole::Direct;
        self.used.push(
            point,
            ValueUse {
                binding,
                role,
                span,
            },
        );
    }

    pub fn using_enclosed(&mut self, point: PointId, binding: BindingId, span: Span) {
        let role = UseRole::Enclosed;
        self.used.push(
            point,
            ValueUse {
                binding,
                role,
                span,
            },
        );
    }

    pub fn release(&mut self, point: PointId, binding: BindingId) {
        self.released.push(point, binding);
    }

    pub fn drop_at(&mut self, point: PointId, value: OpaqueHolder) {
        self.dropped.push(point, value);
    }

    pub fn indexed(self, points: usize) -> (ValueIndex, HolderDrops) {
        let values = ValueIndex::new(
            self.defined.indexed(points),
            self.used.indexed(points),
            self.released.indexed(points),
        );
        (values, HolderDrops::new(self.dropped.indexed(points)))
    }
}
