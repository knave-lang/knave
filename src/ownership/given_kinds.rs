use crate::types::ClosureKind;

#[derive(Clone, Copy)]
pub(super) struct GivenKinds {
    pub(super) named: ClosureKind,
    pub(super) taken: ClosureKind,
}

impl GivenKinds {
    pub(super) const CALLABLE_AGAIN: Self = Self::always(ClosureKind::Fn);

    pub(super) const fn always(kind: ClosureKind) -> Self {
        Self {
            named: kind,
            taken: kind,
        }
    }

    pub(super) fn strongest(kinds: impl IntoIterator<Item = Self>) -> Self {
        (kinds.into_iter()).fold(Self::CALLABLE_AGAIN, |strongest, kinds| Self {
            named: strongest.named.max(kinds.named),
            taken: strongest.taken.max(kinds.taken),
        })
    }
}
