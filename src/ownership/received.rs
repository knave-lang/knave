use crate::types::ClosureKind;

#[derive(Clone, Copy)]
pub(super) enum Received {
    Called(ClosureKind),
    Kept {
        kind: ClosureKind,
        limit: ClosureKind,
    },
    Stored,
}

impl Received {
    pub(super) fn is_kept(self) -> bool {
        !matches!(self, Self::Called(_))
    }

    pub(super) fn through_a_cycle(self) -> Self {
        match self {
            Self::Called(_) => Self::Called(ClosureKind::FnOnce),
            Self::Kept { .. } => Self::Kept {
                kind: ClosureKind::FnOnce,
                limit: ClosureKind::FnOnce,
            },
            Self::Stored => Self::Stored,
        }
    }
}
