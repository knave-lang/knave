use crate::diagnostic::Diagnostics;
use crate::types::pinning::KnownUnreached;

pub struct RefusedRun {
    pub diagnostics: Diagnostics,
    pub unreached: KnownUnreached,
}
