#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResultHolder {
    Value,
    Iterator,
    Items,
}

impl ResultHolder {
    pub fn keeps_an_unnamed_lifetime(self) -> bool {
        self != Self::Items
    }

    pub fn keeps_an_unnamed_generic(self) -> bool {
        self == Self::Iterator
    }
}
