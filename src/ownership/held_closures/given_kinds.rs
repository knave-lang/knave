use crate::types::ClosureKind;

#[derive(Clone, Copy)]
pub(in crate::ownership) struct GivenKinds {
    pub(in crate::ownership) named: ClosureKind,
    pub(in crate::ownership) taken: ClosureKind,
}

impl GivenKinds {
    pub(in crate::ownership) const CALLABLE_AGAIN: Self = Self::always(ClosureKind::Fn);

    pub(in crate::ownership) const fn always(kind: ClosureKind) -> Self {
        Self {
            named: kind,
            taken: kind,
        }
    }

    pub(in crate::ownership) fn strongest(kinds: impl IntoIterator<Item = Self>) -> Self {
        (kinds.into_iter()).fold(Self::CALLABLE_AGAIN, |strongest, kinds| Self {
            named: strongest.named.max(kinds.named),
            taken: strongest.taken.max(kinds.taken),
        })
    }
}
