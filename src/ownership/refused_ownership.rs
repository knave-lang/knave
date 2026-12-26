use super::kept_value_reports::KeptValueReports;
use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Debug, Default)]
pub struct RefusedOwnership {
    pub diagnostics: Diagnostics,
    pub kept_values: KeptValueReports,
    pub inferred_copies: InferredCopies,
}

impl From<Diagnostics> for RefusedOwnership {
    fn from(diagnostics: Diagnostics) -> Self {
        Self {
            diagnostics,
            ..Self::default()
        }
    }
}
