use super::holdings::Holdings;
use super::point_id::PointId;

pub struct ReceivingCall {
    begun: PointId,
    made: PointId,
    called: Option<Box<Holdings>>,
}

impl ReceivingCall {
    pub fn new(begun: PointId, made: PointId, called: &Holdings) -> Self {
        let holds_something = *called != Holdings::default();
        Self {
            begun,
            made,
            called: holds_something.then(|| Box::new(called.clone())),
        }
    }

    pub fn made_at(&self) -> PointId {
        self.made
    }

    pub fn called(&self) -> Holdings {
        self.called.as_deref().cloned().unwrap_or_default()
    }

    pub fn evaluates(&self, point: PointId) -> bool {
        self.begun < point && point < self.made
    }
}
