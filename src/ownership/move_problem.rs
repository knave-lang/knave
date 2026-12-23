use super::moving_read::MovingRead;
use crate::diagnostic::Diagnostic;

pub struct MoveProblem {
    pub diagnostic: Diagnostic,
    pub moved: Option<MovingRead>,
    pub is_decided: bool,
}
