use crate::diagnostic::Diagnostics;
use crate::types::instantiation::KnownUnreached;

pub struct RefusedRun {
    pub diagnostics: Diagnostics,
    pub unreached: KnownUnreached,
}
