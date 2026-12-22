#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanicKinds(u8);

impl PanicKinds {
    pub const NONE: Self = Self(0);
    pub const ARITHMETIC: Self = Self(1);
    pub const INDEX: Self = Self(2);
    pub const CALL: Self = Self(4);

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn number(self) -> usize {
        usize::from(self.0)
    }
}
