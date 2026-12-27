use crate::reader::{Number, NumberValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LintThreshold(u32);

impl LintThreshold {
    pub(super) const MAXIMUM: u32 = u32::MAX;

    pub(super) fn read(number: &Number) -> Option<Self> {
        match number.value() {
            NumberValue::Integer(value) => u32::try_from(*value).ok().map(Self),
            NumberValue::Float(_) => None,
        }
    }

    pub fn count(self) -> u32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::LintThreshold;
    use crate::reader::{Number, NumberValue};

    struct ThresholdFixture;

    impl ThresholdFixture {
        fn count(value: NumberValue) -> Option<u32> {
            LintThreshold::read(&Number::new("", value)).map(LintThreshold::count)
        }
    }

    #[test]
    fn a_whole_number_from_zero_to_the_maximum_is_a_threshold() {
        for count in [0, 15, LintThreshold::MAXIMUM] {
            let value = NumberValue::Integer(count.into());
            assert_eq!(ThresholdFixture::count(value), Some(count));
        }
    }

    #[test]
    fn a_number_outside_that_range_is_no_threshold() {
        for number in [-1, i128::from(LintThreshold::MAXIMUM) + 1] {
            assert_eq!(ThresholdFixture::count(NumberValue::Integer(number)), None);
        }
    }

    #[test]
    fn a_fraction_is_no_threshold() {
        assert_eq!(ThresholdFixture::count(NumberValue::Float(1.5)), None);
    }
}
