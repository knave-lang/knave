use std::cmp::Ordering;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WideInteger {
    sign: Sign,
    magnitude: u128,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sign {
    Negative,
    NonNegative,
}

impl WideInteger {
    pub const ZERO: Self = Self::signed(Sign::NonNegative, 0);
    pub const MINUS_ONE: Self = Self::signed(Sign::Negative, 1);

    pub fn negated(self) -> Self {
        let sign = match self.sign {
            Sign::Negative => Sign::NonNegative,
            Sign::NonNegative => Sign::Negative,
        };
        Self::signed(sign, self.magnitude)
    }

    pub(super) fn checked_add(self, other: Self) -> Option<Self> {
        if self.sign == other.sign {
            let magnitude = self.magnitude.checked_add(other.magnitude)?;
            return Some(Self::signed(self.sign, magnitude));
        }
        let (larger, smaller) = if self.magnitude >= other.magnitude {
            (self, other)
        } else {
            (other, self)
        };
        Some(Self::signed(
            larger.sign,
            larger.magnitude - smaller.magnitude,
        ))
    }

    pub(super) fn checked_sub(self, other: Self) -> Option<Self> {
        self.checked_add(other.negated())
    }

    pub(super) fn checked_mul(self, other: Self) -> Option<Self> {
        let magnitude = self.magnitude.checked_mul(other.magnitude)?;
        Some(Self::signed(self.sign_of_product(other), magnitude))
    }

    pub(super) fn checked_div(self, other: Self) -> Option<Self> {
        let magnitude = self.magnitude.checked_div(other.magnitude)?;
        Some(Self::signed(self.sign_of_product(other), magnitude))
    }

    pub(super) fn checked_rem(self, other: Self) -> Option<Self> {
        let magnitude = self.magnitude.checked_rem(other.magnitude)?;
        Some(Self::signed(self.sign, magnitude))
    }

    fn sign_of_product(self, other: Self) -> Sign {
        if self.sign == other.sign {
            Sign::NonNegative
        } else {
            Sign::Negative
        }
    }

    const fn signed(sign: Sign, magnitude: u128) -> Self {
        let sign = if magnitude == 0 {
            Sign::NonNegative
        } else {
            sign
        };
        Self { sign, magnitude }
    }
}

impl From<i128> for WideInteger {
    fn from(value: i128) -> Self {
        let sign = if value.is_negative() {
            Sign::Negative
        } else {
            Sign::NonNegative
        };
        Self::signed(sign, value.unsigned_abs())
    }
}

impl From<u128> for WideInteger {
    fn from(value: u128) -> Self {
        Self::signed(Sign::NonNegative, value)
    }
}

impl Ord for WideInteger {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.sign, other.sign) {
            (Sign::NonNegative, Sign::NonNegative) => self.magnitude.cmp(&other.magnitude),
            (Sign::Negative, Sign::Negative) => other.magnitude.cmp(&self.magnitude),
            (Sign::Negative, Sign::NonNegative) => Ordering::Less,
            (Sign::NonNegative, Sign::Negative) => Ordering::Greater,
        }
    }
}

impl PartialOrd for WideInteger {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for WideInteger {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = match self.sign {
            Sign::Negative => "-",
            Sign::NonNegative => "",
        };
        write!(formatter, "{sign}{}", self.magnitude)
    }
}

#[cfg(test)]
mod tests {
    use super::WideInteger;

    struct IntegerFixture;

    impl IntegerFixture {
        const LARGEST: u128 = u128::MAX;

        fn largest() -> WideInteger {
            WideInteger::from(Self::LARGEST)
        }

        fn small(value: i128) -> WideInteger {
            WideInteger::from(value)
        }
    }

    #[test]
    fn adds_and_subtracts_across_zero() {
        for (left, right, sum) in [(2, 3, 5), (-2, -3, -5), (2, -3, -1), (-2, 3, 1), (3, -3, 0)] {
            let [left, right, sum] = [left, right, sum].map(IntegerFixture::small);
            assert_eq!(left.checked_add(right), Some(sum));
            assert_eq!(sum.checked_sub(right), Some(left));
        }
    }

    #[test]
    fn multiplies_divides_and_takes_a_remainder_as_rust_does() {
        for left in [-7_i128, 7] {
            for right in [-2_i128, 2] {
                let [dividend, divisor] = [left, right].map(IntegerFixture::small);
                let known = |value: i128| Some(IntegerFixture::small(value));
                assert_eq!(dividend.checked_mul(divisor), known(left * right));
                assert_eq!(dividend.checked_div(divisor), known(left / right));
                assert_eq!(dividend.checked_rem(divisor), known(left % right));
            }
        }
    }

    #[test]
    fn holds_no_result_past_the_largest_magnitude() {
        let largest = IntegerFixture::largest();
        let one = IntegerFixture::small(1);
        assert_eq!(largest.checked_add(one), None);
        assert_eq!(largest.negated().checked_sub(one), None);
        assert_eq!(largest.checked_mul(IntegerFixture::small(2)), None);
        assert_eq!(largest.checked_mul(one), Some(largest));
    }

    #[test]
    fn has_no_quotient_by_zero() {
        let one = IntegerFixture::small(1);
        assert_eq!(one.checked_div(WideInteger::ZERO), None);
        assert_eq!(one.checked_rem(WideInteger::ZERO), None);
    }

    #[test]
    fn has_one_zero() {
        assert_eq!(WideInteger::ZERO.negated(), WideInteger::ZERO);
    }

    #[test]
    fn orders_by_value() {
        let ascending = [
            IntegerFixture::largest().negated(),
            IntegerFixture::small(i128::MIN),
            WideInteger::MINUS_ONE,
            WideInteger::ZERO,
            IntegerFixture::small(i128::MAX),
            IntegerFixture::largest(),
        ];
        for (left_position, left) in ascending.iter().enumerate() {
            for (right_position, right) in ascending.iter().enumerate() {
                assert_eq!(left.cmp(right), left_position.cmp(&right_position));
            }
        }
    }

    #[test]
    fn shows_its_sign_and_digits() {
        for value in [i128::MIN, -1, 0, i128::MAX] {
            assert_eq!(IntegerFixture::small(value).to_string(), value.to_string());
        }
        assert_eq!(
            IntegerFixture::largest().to_string(),
            IntegerFixture::LARGEST.to_string()
        );
    }
}
