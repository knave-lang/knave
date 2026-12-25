use super::holdings::Holdings;
use super::point_id::PointId;
use super::value_use::ValueUse;
use crate::core::BindingId;
use crate::source::Span;

pub struct Overwrite {
    pub target: BindingId,
    pub written_at: Span,
    pub point: PointId,
    pub held: Holdings,
}

impl Overwrite {
    pub fn is_written_by(&self, used: &ValueUse) -> bool {
        self.target == used.binding && self.written_at == used.span
    }

    pub fn replaces(&self, value: BindingId, point: PointId) -> bool {
        self.target == value && self.point == point
    }
}
