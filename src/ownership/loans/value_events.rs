use super::closure_holders::ClosureHolders;
use super::dropped_value::DroppedValue;
use super::point_id::PointId;
use super::point_lists::PointLists;
use super::value_index::ValueIndex;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Default)]
pub struct ValueEvents {
    defined: PointLists<BindingId>,
    used: PointLists<ValueUse>,
    released: PointLists<BindingId>,
    dropped: PointLists<DroppedValue>,
    closures: ClosureHolders,
}

impl ValueEvents {
    pub fn define(&mut self, point: PointId, binding: BindingId) {
        self.defined.push(point, binding);
    }

    pub fn using(&mut self, point: PointId, binding: BindingId, span: Span) {
        self.used.push(point, ValueUse { binding, span });
    }

    pub fn release(&mut self, point: PointId, binding: BindingId) {
        self.released.push(point, binding);
    }

    pub fn drop_at(&mut self, point: PointId, value: DroppedValue) {
        self.dropped.push(point, value);
    }

    pub fn closures(&mut self) -> &mut ClosureHolders {
        &mut self.closures
    }

    pub fn indexed(self, points: usize) -> ValueIndex {
        ValueIndex {
            defined: self.defined.indexed(points),
            used: self.used.indexed(points),
            released: self.released.indexed(points),
            dropped: self.dropped.indexed(points),
        }
    }
}
