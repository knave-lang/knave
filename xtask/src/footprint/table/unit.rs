use crate::bench::GroupedCount;

#[derive(Clone, Copy)]
pub enum Unit {
    Milliseconds,
    Megabytes,
    Bytes,
    Times,
}

impl Unit {
    const TENTHS_PER_UNIT: f64 = 10.0;

    pub fn written(self, amount: f64) -> String {
        match self {
            Self::Milliseconds => format!("{:.1} ms", Self::rounded_up(amount)),
            Self::Megabytes => format!("{:.1} MB", Self::rounded_up(amount)),
            Self::Bytes => format!("{} bytes", GroupedCount::new(amount as u64)),
            Self::Times => format!("{:.1} times", Self::rounded_up(amount)),
        }
    }

    fn rounded_up(amount: f64) -> f64 {
        let nearest_tenths = (amount * Self::TENTHS_PER_UNIT).round();
        let nearest = nearest_tenths / Self::TENTHS_PER_UNIT;
        if nearest >= amount {
            nearest
        } else {
            (nearest_tenths + 1.0) / Self::TENTHS_PER_UNIT
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_amount_with_its_unit() {
        assert_eq!(Unit::Milliseconds.written(4.126), "4.2 ms");
        assert_eq!(Unit::Megabytes.written(230.0), "230.0 MB");
        assert_eq!(Unit::Bytes.written(1_937_082.0), "1,937,082 bytes");
        assert_eq!(Unit::Times.written(277.04), "277.1 times");
    }

    #[test]
    fn a_near_miss_reads_as_more_than_its_target() {
        assert_eq!(Unit::Milliseconds.written(25.04), "25.1 ms");
    }

    #[test]
    fn an_amount_just_under_its_target_reads_as_the_target() {
        assert_eq!(Unit::Milliseconds.written(24.91), "25.0 ms");
    }

    #[test]
    fn an_amount_exact_to_one_decimal_stays_as_it_is() {
        assert_eq!(Unit::Megabytes.written(1.1), "1.1 MB");
    }
}
