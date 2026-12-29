use crate::diagnostic::Diagnostic;

pub struct FoundMove {
    pub diagnostic: Diagnostic,
    pub is_decided: bool,
}
