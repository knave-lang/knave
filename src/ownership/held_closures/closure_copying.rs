use super::given_kinds::GivenKinds;
use crate::types::{ClosureKind, Copying};

pub(in crate::ownership) struct ClosureCopying {
    kinds: GivenKinds,
}

impl ClosureCopying {
    pub(in crate::ownership) fn of(kinds: GivenKinds) -> Self {
        Self { kinds }
    }

    pub(in crate::ownership) fn when_moved(&self) -> Copying {
        self.when_read().max(self.kinds.captures())
    }

    pub(in crate::ownership) fn when_read(&self) -> Copying {
        match (self.kinds.named(), self.kinds.taken()) {
            (ClosureKind::Fn, _) => Copying::Copies,
            (_, ClosureKind::Fn) => Copying::Undecided,
            _ => Copying::Moves,
        }
    }

    pub(in crate::ownership) fn when_called(&self) -> Copying {
        match (self.kinds.named(), self.kinds.taken()) {
            (_, ClosureKind::FnOnce) => Copying::Moves,
            (ClosureKind::FnOnce, _) => Copying::Undecided,
            _ => Copying::Copies,
        }
    }
}
