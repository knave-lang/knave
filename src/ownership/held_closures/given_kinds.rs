use crate::types::{ClosureKind, Copying};

#[derive(Clone, Copy)]
pub(in crate::ownership) struct GivenKinds {
    named: ClosureKind,
    taken: ClosureKind,
    captures: Copying,
}

impl GivenKinds {
    pub(in crate::ownership) const CALLABLE_AGAIN: Self = Self::always(ClosureKind::Fn);

    pub(in crate::ownership) const fn new(named: ClosureKind, taken: ClosureKind) -> Self {
        Self {
            named,
            taken,
            captures: Copying::Copies,
        }
    }

    pub(in crate::ownership) fn taking(self, captures: Copying) -> Self {
        Self { captures, ..self }
    }

    pub(in crate::ownership) const fn always(kind: ClosureKind) -> Self {
        Self::new(kind, kind)
    }

    pub(in crate::ownership) fn named(self) -> ClosureKind {
        self.named
    }

    pub(in crate::ownership) fn taken(self) -> ClosureKind {
        self.taken
    }

    pub(in crate::ownership) fn captures(self) -> Copying {
        self.captures
    }

    pub(in crate::ownership) fn strongest(kinds: impl IntoIterator<Item = Self>) -> Self {
        (kinds.into_iter()).fold(Self::CALLABLE_AGAIN, |strongest, kinds| Self {
            named: strongest.named.max(kinds.named),
            taken: strongest.taken.max(kinds.taken),
            captures: strongest.captures.max(kinds.captures),
        })
    }
}
