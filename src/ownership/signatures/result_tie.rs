#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultTie {
    NamedLifetime,
    LentParameter,
    Untied,
}

impl ResultTie {
    pub fn is_named(self) -> bool {
        self == Self::NamedLifetime
    }

    pub fn is_untied(self) -> bool {
        self == Self::Untied
    }
}
