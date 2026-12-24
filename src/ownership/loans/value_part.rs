#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ValuePart(u32);

impl ValuePart {
    pub const WHOLE: Self = Self(1);
    pub const COMPUTING: Self = Self(0);
    pub const MOST_POSITIONS: usize = 1 << Self::STEP_BITS;

    const STEP_BITS: u32 = 4;
    const MOST_STEPS: u32 = (u32::BITS - 1) / Self::STEP_BITS;

    pub fn at(self, position: usize) -> Self {
        self.then(Self(
            (1 << Self::STEP_BITS) | (position % Self::MOST_POSITIONS) as u32,
        ))
    }

    pub fn then(self, inner: Self) -> Self {
        if self.steps() + inner.steps() > Self::MOST_STEPS {
            return self;
        }
        let width = inner.steps() * Self::STEP_BITS;
        Self((self.0 << width) | (inner.0 & !(1 << width)))
    }

    pub fn behind(self, outer: Self) -> Option<Self> {
        let width = self.steps().checked_sub(outer.steps())? * Self::STEP_BITS;
        (self.0 >> width == outer.0).then_some(Self((1 << width) | (self.0 & ((1 << width) - 1))))
    }

    fn steps(self) -> u32 {
        self.0.checked_ilog2().unwrap_or_default() / Self::STEP_BITS
    }
}

#[cfg(test)]
mod tests {
    use super::ValuePart;

    struct PartFixture;

    impl PartFixture {
        fn along(positions: &[usize]) -> ValuePart {
            (positions.iter()).fold(ValuePart::WHOLE, |part, position| part.at(*position))
        }
    }

    #[test]
    fn a_part_behind_an_outer_part_keeps_only_the_steps_past_it() {
        let nested = PartFixture::along(&[1, 0, 15]);
        assert_eq!(
            nested.behind(PartFixture::along(&[1])),
            Some(PartFixture::along(&[0, 15]))
        );
        assert_eq!(nested.behind(nested), Some(ValuePart::WHOLE));
        assert_eq!(nested.behind(PartFixture::along(&[0])), None);
        assert_eq!(PartFixture::along(&[1]).behind(nested), None);
    }

    #[test]
    fn a_part_of_a_part_takes_the_steps_of_both() {
        let outer = PartFixture::along(&[0, 1]);
        assert_eq!(
            outer.then(PartFixture::along(&[2])),
            PartFixture::along(&[0, 1, 2])
        );
        assert_eq!(outer.then(ValuePart::WHOLE), outer);
        assert_eq!(ValuePart::WHOLE.then(outer), outer);
    }

    #[test]
    fn a_part_nested_too_deep_stays_the_part_around_it() {
        let deepest = PartFixture::along(&[1; 7]);
        assert_eq!(deepest.at(0), deepest);
        assert_ne!(
            PartFixture::along(&[1; 6]).at(0),
            PartFixture::along(&[1; 6])
        );
    }
}
