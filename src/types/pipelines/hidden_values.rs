#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenValues {
    Closures,
    Iterators,
    ClosuresAndIterators,
}

impl HiddenValues {
    pub fn include_a_closure(self) -> bool {
        self != Self::Iterators
    }

    pub fn joined(self, other: Self) -> Self {
        if self == other {
            self
        } else {
            Self::ClosuresAndIterators
        }
    }
}
