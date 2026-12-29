use rustc_hash::FxHashSet;

use super::received::Received;
use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Clone, Copy, Default)]
pub(super) enum KeptPasses<'p> {
    #[default]
    OfAnyKind,
    LimitedFor(&'p FxHashSet<BindingId>),
}

impl KeptPasses<'_> {
    pub(super) fn follow_callers(self) -> bool {
        matches!(self, Self::OfAnyKind)
    }

    pub(super) fn allowed_kind(self, passed: BindingId, received: Received) -> ClosureKind {
        self.demanded_kind(received)
            .unwrap_or_else(|| self.stored_kind(passed))
    }

    pub(super) fn demanded_kind(self, received: Received) -> Option<ClosureKind> {
        match received {
            Received::Called(kind) => Some(kind),
            Received::Kept { limit, .. } if self.follow_callers() => Some(limit),
            Received::Kept { kind, .. } => Some(kind),
            Received::Stored => None,
        }
    }

    fn stored_kind(self, passed: BindingId) -> ClosureKind {
        match self {
            Self::OfAnyKind => ClosureKind::FnOnce,
            Self::LimitedFor(parameters) if parameters.contains(&passed) => ClosureKind::Fn,
            Self::LimitedFor(_) => ClosureKind::FnMut,
        }
    }
}
