use super::moving_read::MovingRead;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;

pub struct MoveProblem {
    pub diagnostic: Diagnostic,
    pub moved: Option<MovingRead>,
    pub used: Option<BindingId>,
    pub is_decided: bool,
}
