use super::given_kinds::GivenKinds;
use crate::types::ClosureKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Copying {
    Copies,
    Undecided,
    Moves,
}

impl Copying {
    pub(super) fn of_closure(kinds: GivenKinds) -> Self {
        match (kinds.named, kinds.taken) {
            (ClosureKind::Fn, _) => Self::Copies,
            (_, ClosureKind::Fn) => Self::Undecided,
            _ => Self::Moves,
        }
    }

    pub(super) fn of_called(kinds: GivenKinds) -> Self {
        match (kinds.named, kinds.taken) {
            (_, ClosureKind::FnOnce) => Self::Moves,
            (ClosureKind::FnOnce, _) => Self::Undecided,
            _ => Self::Copies,
        }
    }
}
