use super::escaped_temporaries::EscapedTemporaries;
use crate::diagnostic::Diagnostic;

#[derive(Default)]
pub struct LoanReport {
    pub conflicts: Vec<Diagnostic>,
    pub escaped_temporaries: EscapedTemporaries,
}
