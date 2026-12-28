use super::call_points::CallPoints;
use super::holdings::Holdings;
use super::point_id::PointId;
use super::temporary_scope::TemporaryScope;

pub struct ReceivingCall {
    points: CallPoints,
    called: Option<Box<Holdings>>,
    temporary_scope: Option<TemporaryScope>,
}

impl ReceivingCall {
    pub fn new(
        points: CallPoints,
        called: &Holdings,
        temporary_scope: Option<TemporaryScope>,
    ) -> Self {
        Self {
            points,
            called: (!called.is_empty()).then(|| Box::new(called.clone())),
            temporary_scope,
        }
    }

    pub fn made_at(&self) -> PointId {
        self.points.made
    }

    pub fn called(&self) -> Holdings {
        self.called.as_deref().cloned().unwrap_or_default()
    }

    pub fn evaluates(&self, point: PointId) -> bool {
        self.points.begun < point && point < self.points.made
    }

    pub fn is_template_call(&self) -> bool {
        self.temporary_scope.is_some()
    }

    pub fn temporary_scope(&self) -> Option<&TemporaryScope> {
        self.temporary_scope.as_ref()
    }

    pub fn temporary_scope_mut(&mut self) -> Option<&mut TemporaryScope> {
        self.temporary_scope.as_mut()
    }
}
