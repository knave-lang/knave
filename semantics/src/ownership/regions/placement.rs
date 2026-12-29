#[derive(Clone, Copy, PartialEq)]
pub(super) enum Placement {
    Alone,
    Meeting,
}

impl Placement {
    pub(super) fn or(self, other: Self) -> Self {
        match self {
            Self::Alone => other,
            Self::Meeting => Self::Meeting,
        }
    }
}
