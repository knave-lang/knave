use crate::core::BindingId;
use crate::types::ClosureKind;

#[derive(Clone, Copy, Default)]
pub(super) enum KeptPasses<'p> {
    #[default]
    OfAnyKind,
    LimitedFor(&'p [BindingId]),
}

impl KeptPasses<'_> {
    pub(super) fn allowed_kind(self, passed: BindingId) -> ClosureKind {
        match self {
            Self::OfAnyKind => ClosureKind::FnOnce,
            Self::LimitedFor(parameters) if parameters.contains(&passed) => ClosureKind::Fn,
            Self::LimitedFor(_) => ClosureKind::FnMut,
        }
    }
}
