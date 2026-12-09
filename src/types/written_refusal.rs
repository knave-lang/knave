use super::read_kind::ReadKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum WrittenRefusal {
    Read(ReadRefusal),
    Use(UseRefusal),
}

impl WrittenRefusal {
    pub(super) fn passes_to_callers(self) -> bool {
        matches!(self, Self::Read(_) | Self::Use(UseRefusal::NameTaken))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum ReadRefusal {
    Differing,
    Function,
    Open,
    OpenStruct,
    Otherwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum UseRefusal {
    ChangesField,
    MovesOwner,
    BorrowLeaves,
    ValueLeaves,
    NameTaken,
}

impl UseRefusal {
    pub(super) fn leaving(kind: ReadKind) -> Self {
        match kind {
            ReadKind::Value => Self::ValueLeaves,
            ReadKind::StoredBorrow | ReadKind::BorrowOfStruct => Self::BorrowLeaves,
        }
    }
}
