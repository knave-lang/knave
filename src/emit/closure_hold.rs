use crate::types::{Type, TypeVar};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ClosureHold {
    Unknown,
    Settled,
    Enclosed,
    Coercible,
}

impl ClosureHold {
    const ALL: [Self; 4] = [
        Self::Unknown,
        Self::Settled,
        Self::Enclosed,
        Self::Coercible,
    ];

    pub(super) fn marker(self) -> Type {
        Type::Var(TypeVar::new(self as usize))
    }

    pub(super) fn marked(marker: TypeVar) -> Self {
        (Self::ALL.into_iter())
            .find(|hold| *hold as usize == marker.index())
            .unwrap_or(Self::Unknown)
    }

    pub(super) fn needs_written_type(self) -> bool {
        matches!(self, Self::Unknown | Self::Coercible)
    }

    pub(super) fn enclosed(self) -> Self {
        match self {
            Self::Coercible => Self::Enclosed,
            _ => self,
        }
    }

    pub(super) fn taken_out(self) -> Self {
        match self {
            Self::Enclosed => Self::Coercible,
            _ => self,
        }
    }
}
