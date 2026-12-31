use super::values_by_size::ValuesBySize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Growth {
    counts: ValuesBySize<u64>,
}

impl Growth {
    pub const MAXIMUM_GROWTH_EXPONENT: f64 = 1.2;

    pub fn new(counts: ValuesBySize<u64>) -> Self {
        Self { counts }
    }

    pub fn counts(&self) -> ValuesBySize<u64> {
        self.counts
    }

    pub fn reaches_limit(&self) -> bool {
        self.exponent() >= Self::MAXIMUM_GROWTH_EXPONENT
    }

    pub fn exponent(&self) -> f64 {
        let [smallest, middle, largest] = self.counts;
        let first_rise = middle.saturating_sub(smallest);
        let second_rise = largest.saturating_sub(middle);
        match (first_rise, second_rise) {
            (_, 0) => 0.0,
            (0, _) => f64::INFINITY,
            (first, second) => (second as f64 / first as f64).log2(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct GrowthFixture;

    impl GrowthFixture {
        const FIXED_COST: u64 = 5_000_000;

        fn of(count_at: impl Fn(u64) -> u64) -> Growth {
            Growth::new([100, 200, 400].map(|size| Self::FIXED_COST + count_at(size)))
        }

        fn rising_by(first: u64, second: u64) -> Growth {
            Growth::new([1_000, 1_000 + first, 1_000 + first + second])
        }
    }

    #[test]
    fn a_fixed_cost_does_not_hide_the_exponent() {
        assert_eq!(GrowthFixture::of(|size| 3 * size).exponent(), 1.0);
        assert_eq!(GrowthFixture::of(|size| 3 * size * size).exponent(), 2.0);
    }

    #[test]
    fn the_limit_lies_between_linear_and_quadratic_growth() {
        assert!(!GrowthFixture::of(|size| size).reaches_limit());
        assert!(GrowthFixture::of(|size| size * size).reaches_limit());
    }

    #[test]
    fn an_exponent_just_under_the_limit_passes() {
        assert!(!GrowthFixture::rising_by(10_000, 22_973).reaches_limit());
        assert!(GrowthFixture::rising_by(10_000, 22_974).reaches_limit());
    }

    #[test]
    fn a_count_that_stops_rising_does_not_grow() {
        assert_eq!(GrowthFixture::rising_by(10, 0).exponent(), 0.0);
        assert_eq!(Growth::new([300, 200, 100]).exponent(), 0.0);
    }

    #[test]
    fn a_count_that_starts_rising_late_reaches_the_limit() {
        assert!(GrowthFixture::rising_by(0, 10).reaches_limit());
    }
}
