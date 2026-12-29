use crate::bench::GroupedCount;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Milliseconds,
    Megabytes,
    Bytes,
    Times,
}

impl Unit {
    pub fn written(self, amount: f64) -> String {
        match self {
            Self::Milliseconds => format!("{amount:.1} ms"),
            Self::Megabytes => format!("{amount:.1} MB"),
            Self::Bytes => format!("{} bytes", GroupedCount::new(amount as u64)),
            Self::Times => format!("{amount:.1} times"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_amount_with_its_unit() {
        assert_eq!(Unit::Milliseconds.written(4.126), "4.1 ms");
        assert_eq!(Unit::Megabytes.written(230.0), "230.0 MB");
        assert_eq!(Unit::Bytes.written(1_937_082.0), "1,937,082 bytes");
        assert_eq!(Unit::Times.written(277.04), "277.0 times");
    }
}
