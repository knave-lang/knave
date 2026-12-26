use super::loan_depth::LoanDepth;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DepthSet(u16);

impl DepthSet {
    pub const TOP: Self = Self(1);
    const DEEPEST: u16 = 1 << (LoanDepth::LAYERS - 1);

    pub fn at_or_beneath(depth: LoanDepth) -> Self {
        Self(u16::MAX << depth.index())
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, depth: LoanDepth) -> bool {
        self.0 & (1 << depth.index()) != 0
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn shifted(self, offset: isize) -> Self {
        let deepest = self.0 & Self::DEEPEST;
        let above = u32::from(self.0 & !Self::DEEPEST);
        let layers = offset.unsigned_abs().min(LoanDepth::LAYERS);
        let shifted = if offset < 0 {
            above >> layers
        } else {
            above << layers
        };
        let [low, high, ..] = shifted.to_le_bytes();
        let kept = u16::from_le_bytes([low, high]);
        let is_past_the_deepest = shifted > u32::from(u16::MAX);
        Self(
            deepest
                | kept
                | if is_past_the_deepest {
                    Self::DEEPEST
                } else {
                    0
                },
        )
    }

    pub fn depths(self) -> impl Iterator<Item = LoanDepth> {
        (0..LoanDepth::LAYERS)
            .map(LoanDepth::at)
            .filter(move |depth| self.contains(*depth))
    }
}

impl From<LoanDepth> for DepthSet {
    fn from(depth: LoanDepth) -> Self {
        Self(1 << depth.index())
    }
}

#[cfg(test)]
mod tests {
    use super::DepthSet;
    use crate::ownership::loans::loan_depth::LoanDepth;

    struct Depths;

    impl Depths {
        fn of(indexes: &[usize]) -> DepthSet {
            indexes
                .iter()
                .map(|index| DepthSet::from(LoanDepth::at(*index)))
                .fold(DepthSet::default(), DepthSet::union)
        }
    }

    #[test]
    fn a_shift_moves_each_depth_and_drops_the_ones_above_the_top() {
        assert_eq!(Depths::of(&[0, 2]).shifted(1), Depths::of(&[1, 3]));
        assert_eq!(Depths::of(&[0, 2]).shifted(-1), Depths::of(&[1]));
        assert!(Depths::of(&[0]).shifted(-1).is_empty());
    }

    #[test]
    fn a_depth_past_the_deepest_stays_at_the_deepest() {
        let deepest = LoanDepth::DEEPEST.index();
        assert_eq!(
            Depths::of(&[deepest - 1]).shifted(4),
            Depths::of(&[deepest])
        );
        assert_eq!(Depths::of(&[deepest]).shifted(-1), Depths::of(&[deepest]));
    }

    #[test]
    fn a_set_at_or_beneath_a_depth_leaves_out_the_depths_above_it() {
        let beneath = DepthSet::at_or_beneath(LoanDepth::at(2));
        assert!(!beneath.contains(LoanDepth::at(1)));
        assert_eq!(beneath.depths().next(), Some(LoanDepth::at(2)));
        assert!(beneath.contains(LoanDepth::DEEPEST));
    }
}
