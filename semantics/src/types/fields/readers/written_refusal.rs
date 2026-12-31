use crate::source::Span;
use crate::types::fields::ReadKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum WrittenRefusal {
    Read(ReadRefusal),
    Use(UseRefusal),
}

impl WrittenRefusal {
    pub(in crate::types) fn passed_cause(self) -> Option<PassedCause> {
        match self {
            Self::Read(_) => Some(PassedCause::Read),
            Self::Use(UseRefusal::NameTaken) => Some(PassedCause::NameTaken),
            Self::Use(_) => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::types) enum PassedCause {
    Read,
    NameTaken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum ReadRefusal {
    Differing,
    Function,
    FunctionBesideWrapper,
    Open,
    OpenStruct,
    Otherwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::types) enum UseRefusal {
    ChangesField,
    MovesOwner(Span),
    BorrowLeaves,
    ValueLeaves,
    NameTaken,
}

impl UseRefusal {
    pub(in crate::types) fn leaving(kind: ReadKind) -> Self {
        match kind {
            ReadKind::Value => Self::ValueLeaves,
            ReadKind::StoredBorrow | ReadKind::BorrowOfStruct => Self::BorrowLeaves,
        }
    }
}
