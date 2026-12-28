use super::holdings::Holdings;
use super::point_id::PointId;

pub struct ReceivingCall {
    pub begun: PointId,
    pub made: PointId,
    pub called: Holdings,
}

impl ReceivingCall {
    pub fn evaluates(&self, point: PointId) -> bool {
        self.begun < point && point < self.made
    }
}
