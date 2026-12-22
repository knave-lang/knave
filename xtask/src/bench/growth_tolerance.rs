use std::fmt;

use super::change::Change;

pub struct GrowthTolerance {
    percent: u64,
    smallest_gated_share_percent: Option<u64>,
}

impl GrowthTolerance {
    const HUNDREDTHS_PER_PERCENT: u64 = 100;

    pub const fn of_subject(percent: u64) -> Self {
        Self {
            percent,
            smallest_gated_share_percent: None,
        }
    }

    pub const fn of_subject_and_program(percent: u64, smallest_gated_share_percent: u64) -> Self {
        Self {
            percent,
            smallest_gated_share_percent: Some(smallest_gated_share_percent),
        }
    }

    pub fn is_exceeded_by(&self, change: &Change, program_total: Option<u64>) -> bool {
        change.rises_more_than_percent(self.percent)
            && program_total
                .zip(self.program_hundredths())
                .is_none_or(|(total, hundredths)| {
                    change.rises_more_than_hundredths_of_percent_of(total, hundredths)
                })
    }

    fn program_hundredths(&self) -> Option<u64> {
        self.smallest_gated_share_percent
            .map(|share| self.percent * share)
    }
}

impl fmt::Display for GrowthTolerance {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        write!(formatter, "{}%", self.percent)?;
        match self.program_hundredths() {
            Some(hundredths) => write!(
                formatter,
                " and by more than {}.{:02}% of the program's instructions",
                hundredths / Self::HUNDREDTHS_PER_PERCENT,
                hundredths % Self::HUNDREDTHS_PER_PERCENT
            ),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct ToleranceFixture;

    impl ToleranceFixture {
        const PROGRAM_TOTAL: u64 = 1_000_000;

        fn fails(before: u64, after: u64) -> bool {
            GrowthTolerance::of_subject_and_program(1, 1)
                .is_exceeded_by(&Change::new(before, after), Some(Self::PROGRAM_TOTAL))
        }
    }

    #[test]
    fn a_subject_below_the_smallest_share_may_rise_by_its_percent() {
        assert!(!ToleranceFixture::fails(1_000, 1_010));
    }

    #[test]
    fn a_subject_below_the_smallest_share_may_rise_past_its_percent_within_the_program_bound() {
        assert!(!ToleranceFixture::fails(1_000, 1_011));
        assert!(!ToleranceFixture::fails(1_000, 1_100));
        assert!(!ToleranceFixture::fails(9_999, 10_099));
    }

    #[test]
    fn a_subject_below_the_smallest_share_fails_past_the_program_bound() {
        assert!(ToleranceFixture::fails(1_000, 1_101));
        assert!(ToleranceFixture::fails(9_999, 10_100));
    }

    #[test]
    fn a_subject_of_the_smallest_share_keeps_the_percent_rule() {
        assert!(!ToleranceFixture::fails(10_000, 10_100));
        assert!(ToleranceFixture::fails(10_000, 10_101));
    }

    #[test]
    fn a_subject_above_the_smallest_share_keeps_the_percent_rule() {
        assert!(!ToleranceFixture::fails(500_000, 505_000));
        assert!(ToleranceFixture::fails(500_000, 505_001));
    }

    #[test]
    fn a_tolerance_of_the_subject_ignores_the_program() {
        let tolerance = GrowthTolerance::of_subject(1);
        let rise = Change::new(100, 102);
        assert!(tolerance.is_exceeded_by(&rise, Some(ToleranceFixture::PROGRAM_TOTAL)));
    }

    #[test]
    fn a_program_without_a_total_keeps_the_percent_rule() {
        let tolerance = GrowthTolerance::of_subject_and_program(1, 1);
        assert!(!tolerance.is_exceeded_by(&Change::new(1_000, 1_010), None));
        assert!(tolerance.is_exceeded_by(&Change::new(1_000, 1_011), None));
    }

    #[test]
    fn states_each_bound_it_applies() {
        assert_eq!(GrowthTolerance::of_subject(1).to_string(), "1%");
        assert_eq!(
            GrowthTolerance::of_subject_and_program(1, 1).to_string(),
            "1% and by more than 0.01% of the program's instructions"
        );
    }
}
