use super::holdings::Holdings;
use super::point_id::PointId;
use super::temporary_scope::TemporaryScope;

pub struct ReceivingCall {
    begun: PointId,
    made: PointId,
    called: Option<Box<Holdings>>,
    left: Option<TemporaryScope>,
}

impl ReceivingCall {
    pub fn new(begun: PointId, made: PointId, called: &Holdings) -> Self {
        let holds_something = *called != Holdings::default();
        Self {
            begun,
            made,
            called: holds_something.then(|| Box::new(called.clone())),
            left: None,
        }
    }

    pub fn leaving_temporaries(self) -> Self {
        Self {
            left: Some(TemporaryScope::default()),
            ..self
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

    pub fn left(&self) -> Option<&TemporaryScope> {
        self.left.as_ref()
    }

    pub fn left_mut(&mut self) -> Option<&mut TemporaryScope> {
        self.left.as_mut()
    }
}
