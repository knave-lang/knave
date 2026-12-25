use crate::diagnostic::Diagnostics;
use crate::types::InferredCopies;

#[derive(Debug)]
pub struct RefusedOwnership {
    pub diagnostics: Diagnostics,
    pub inferred_copies: InferredCopies,
}

impl RefusedOwnership {
    pub fn new(diagnostics: Diagnostics, inferred_copies: InferredCopies) -> Self {
        Self {
            diagnostics,
            inferred_copies,
        }
    }
}

impl From<Diagnostics> for RefusedOwnership {
    fn from(diagnostics: Diagnostics) -> Self {
        Self::new(diagnostics, InferredCopies::default())
    }
}
