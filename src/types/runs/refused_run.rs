use crate::diagnostic::Diagnostics;
use crate::types::copy::InferredCopies;
use crate::types::pinning::KnownUnreached;

pub struct RefusedRun {
    pub diagnostics: Diagnostics,
    pub inferred_copies: InferredCopies,
    pub unreached: KnownUnreached,
}
