use super::refused::Refused;
use crate::diagnostic::Diagnostics;

pub(super) type RefusedRuns = Refused<Diagnostics, Diagnostics>;

impl RefusedRuns {
    pub(super) fn diagnostics(&self) -> &Diagnostics {
        match self {
            Self::Typing(diagnostics) | Self::Ownership(diagnostics) => diagnostics,
        }
    }

    pub(super) fn into_diagnostics(self) -> Diagnostics {
        match self {
            Self::Typing(diagnostics) | Self::Ownership(diagnostics) => diagnostics,
        }
    }
}
