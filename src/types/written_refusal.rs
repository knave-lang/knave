use super::read_kind::ReadKind;
use crate::source::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum WrittenRefusal {
    Read(ReadRefusal),
    Use(UseRefusal),
}

impl WrittenRefusal {
    pub(super) fn passed_cause(self) -> Option<PassedCause> {
        match self {
            Self::Read(_) => Some(PassedCause::Read),
            Self::Use(UseRefusal::NameTaken | UseRefusal::ChangingNameTaken) => {
                Some(PassedCause::NameTaken)
            }
            Self::Use(_) => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum PassedCause {
    Read,
    NameTaken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ReadRefusal {
    Differing,
    Function,
    FunctionBesideWrapper,
    Open,
    OpenStruct,
    Otherwise,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum UseRefusal {
    Changes(ChangeRefusal),
    MovesOwner(Span),
    BorrowLeaves,
    ValueLeaves,
    NameTaken,
    ChangingNameTaken,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ChangeRefusal {
    LendsWhileChanging,
    RunsAClosureBeforeARead(Span),
    HoldsAShownValue(Span),
    BorrowingField,
    SharedOwner,
}

impl UseRefusal {
    pub(super) fn leaving(kind: ReadKind) -> Self {
        match kind {
            ReadKind::Value => Self::ValueLeaves,
            ReadKind::StoredBorrow | ReadKind::BorrowOfStruct => Self::BorrowLeaves,
        }
    }
}
