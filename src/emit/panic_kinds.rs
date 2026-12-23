use super::panic_span_encoding::PanicSpanEncoding;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanicKinds(usize);

impl PanicKinds {
    pub const NONE: Self = Self(0);
    pub const ARITHMETIC: Self = Self(PanicSpanEncoding::ARITHMETIC);
    pub const INDEX: Self = Self(PanicSpanEncoding::INDEX);
    pub const CALL: Self = Self(PanicSpanEncoding::CALL);

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn number(self) -> usize {
        self.0
    }
}
