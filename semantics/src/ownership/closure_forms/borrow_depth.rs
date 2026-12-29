#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct BorrowDepth(usize);

impl BorrowDepth {
    pub(super) const OUTERMOST: Self = Self(0);
    const DEEPEST: usize = 15;

    pub(super) fn is_outermost(self) -> bool {
        self == Self::OUTERMOST
    }

    pub(super) fn beneath(self, layers: usize) -> Self {
        Self((self.0 + layers).min(Self::DEEPEST))
    }

    pub(super) fn inside(self, layers: usize) -> Self {
        Self(self.0.saturating_sub(layers))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_borrow_beneath_ever_more_layers_reaches_a_deepest_depth() {
        let deep = BorrowDepth::OUTERMOST.beneath(100);
        assert!(deep == deep.beneath(1));
    }
}
