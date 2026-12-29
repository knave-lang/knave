#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ClosureHold {
    Unknown,
    Settled,
    Enclosed,
    Coercible,
}

impl ClosureHold {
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
