#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoanDepth(u8);

impl LoanDepth {
    pub const TOP: Self = Self(0);
    pub const DEEPEST: Self = Self(15);
    pub const LAYERS: usize = Self::DEEPEST.0 as usize + 1;

    pub fn at(index: usize) -> Self {
        u8::try_from(index).map_or(Self::DEEPEST, |index| Self(index).min(Self::DEEPEST))
    }

    pub fn first_kept_by(offset: isize) -> Self {
        Self::at(offset.min(0).unsigned_abs())
    }

    pub fn shifted(self, offset: isize) -> Option<Self> {
        match self {
            Self::DEEPEST => Some(self),
            _ => self.index().checked_add_signed(offset).map(Self::at),
        }
    }

    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::LoanDepth;

    #[test]
    fn a_depth_past_the_deepest_is_held_at_the_deepest() {
        assert_eq!(
            LoanDepth::at(LoanDepth::DEEPEST.index() + 3),
            LoanDepth::DEEPEST
        );
        assert_eq!(
            LoanDepth::at(LoanDepth::DEEPEST.index() - 1).shifted(4),
            Some(LoanDepth::DEEPEST)
        );
    }

    #[test]
    fn the_deepest_depth_stays_deepest_under_any_referent() {
        assert_eq!(LoanDepth::DEEPEST.shifted(-5), Some(LoanDepth::DEEPEST));
    }

    #[test]
    fn a_referent_of_the_top_depth_holds_nothing() {
        assert_eq!(LoanDepth::TOP.shifted(-1), None);
        assert_eq!(LoanDepth::at(2).shifted(-1), Some(LoanDepth::at(1)));
    }
}
