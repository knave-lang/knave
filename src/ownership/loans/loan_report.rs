use super::escaped_temporaries::EscapedTemporaries;
use crate::diagnostic::Diagnostic;

#[derive(Default)]
pub struct LoanReport {
    pub conflicts: Vec<Diagnostic>,
    pub escaped_temporaries: EscapedTemporaries,
}

impl LoanReport {
    pub fn extend(&mut self, other: Self) {
        self.conflicts.extend(other.conflicts);
        self.escaped_temporaries.extend(other.escaped_temporaries);
    }
}
