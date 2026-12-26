use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::source::Span;

pub struct PathProblems;

impl PathProblems {
    pub fn step_after_map_key(step: Span, key: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::STEP_AFTER_MAP_KEY,
            "a map key must be the last step of a path",
            Label::new(step, "this step follows a map key"),
        )
        .with_label(Label::new(key, "this key names a value of a map"))
        .with_help("read the value at the key, change it, and store it at the key")
    }
}
