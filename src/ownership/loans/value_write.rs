use super::holdings::Holdings;
use super::point_id::PointId;
use crate::core::BindingId;

pub struct ValueWrite {
    pub point: PointId,
    pub binding: BindingId,
    pub held: Holdings,
}

impl ValueWrite {
    pub fn holds_a_loan(&self) -> bool {
        self.held.loans().next().is_some() || self.held.values().next().is_some()
    }
}
